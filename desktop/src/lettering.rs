//! The Lettering panel: words and how they're set, in a panel of the
//! work area (see [`crate::panels`] for what a panel does).
//!
//! It has one lettering in hand: the one object picked, where that's
//! lettering and isn't locked, which is set again and sewn again at
//! each change; or, with none picked, the next words to be put on the
//! cloth, by the Type tool's click there or by Add to Design here. Down
//! it: the words, their font, bold and italic and their thread, how
//! tall their capitals are, the room between their letters (all of
//! them, and one pair), between their lines, how wide they're
//! stretched, where their lines line up, what they stand on (a straight
//! line, an arc, or a path that was drawn), and the stitch they're sewn
//! in. A slider dragged is one change to go back over, however far it's
//! dragged; so is everything typed in the field while the keys stay
//! there.
//!
//! The panel's foot says the font in hand and how tall its capitals
//! are.

use crate::document::{self, Document};
use crate::font_browser::{Answer, FontBrowser};
use crate::font_samples::{self, Known};
use crate::icons::{self, Icon};
use crate::panels;
use crate::settings::Settings;
use crate::stitch::{beside, note, percent, rule, slider_row, slider_row_by, titled, toggle_row};
use crate::theme::{self, BOLD, MEDIUM, SEMIBOLD};
use crate::thread_picker::{Chosen, ThreadPicker};
use crate::threads::Thread;
use crate::tools::{Asked, FIRST_THREAD, Tool};
use crate::unit::Unit;
use crate::widgets;
use crate::words::words;
use broidy_engine::geom::{Path, Point, Transform};
use broidy_engine::model::{
    Align, Baseline, Color, FillStitch, Lettering, Object, ObjectId, RunStitch, SatinCorners, SatinStitch, Stitch,
};
use broidy_engine::text;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Painter, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};
use std::collections::HashMap;
use std::ops::RangeInclusive;
use std::sync::{Mutex, OnceLock};

/// How far in from the panel's sides what it shows is.
const SIDE: i8 = 14;
/// A button that's a small picture, across.
const SMALL: f32 = 30.0;
/// How wide the name of a setting is, where what it's set by is beside
/// it (as the Stitch panel has it).
pub(crate) const TITLE: f32 = 92.0;
/// The plain fonts liked for lettering, the best first.
const LIKED: [&str; 7] = [
    "Poppins",
    "Inter",
    "Arial",
    "Helvetica",
    "Liberation Sans",
    "DejaVu Sans",
    "FreeSans",
];
/// What the next words say until they're typed.
const WORDS: &str = "Text";
/// How tall their capitals are, mm; the room added between their
/// letters, mm; and from one line of them to the next, in capitals.
pub(crate) const TALL: f64 = 8.0;
pub(crate) const TRACKING: f64 = 0.4;
pub(crate) const LEADING: f64 = 1.5;
/// The radius an arc is given when words are first set round one, mm:
/// a gentle curve, in the middle of the radius's rail, where the
/// letters of words of any usual size stand clear of one another, to
/// be made tighter from there. (It was 20 mm, round which words of any
/// length ran into one another.)
const ARC: f64 = 200.0;
/// How small and how large the circle that words stand round can be
/// set, mm: from as tight as letters go round, to 5 m, where the words
/// a hoop takes are as good as on a straight line again.
const RADII: (f64, f64) = (8.0, 5000.0);

/// The step a radius is set by, at that radius: half a mm under 100,
/// 5 from there to a metre, 50 beyond.
fn radius_step(mm: f64) -> f64 {
    if mm < 100.0 {
        0.5
    } else if mm < 1000.0 {
        5.0
    } else {
        50.0
    }
}

/// How far along its rail a radius is, from 0 to 1. The rail isn't read
/// evenly: each stretch of it is as many times the radius, so the curve
/// grows gentler by as much all the way along, and the tight arcs
/// aren't crowded into its first few points by the wide ones.
fn radius_share(mm: f64) -> f64 {
    (mm.max(1e-6) / RADII.0).ln() / (RADII.1 / RADII.0).ln()
}

/// The radius that far along the rail, to the nearest it's set by.
fn radius_at(share: f64) -> f64 {
    let mm = RADII.0 * (RADII.1 / RADII.0).powf(share);
    let step = radius_step(mm);
    ((mm / step).round() * step).clamp(RADII.0, RADII.1)
}

/// The radius so many steps on from `mm` (back, with fewer than none):
/// to the next it's set by each time, whatever it was, and no further
/// than the rail's ends (or than where it is, if that's past them).
fn radius_stepped(mm: f64, steps: f64) -> f64 {
    let (low, high) = (RADII.0.min(mm), RADII.1.max(mm));
    let mut to = mm;
    for _ in 0..steps.abs().round() as usize {
        to = if steps > 0.0 {
            let step = radius_step(to);
            ((to / step + 1e-9).floor() + 1.0) * step
        } else {
            // (Down from where the step changes, it's the smaller one.)
            let step = radius_step(to - 1e-9);
            ((to / step - 1e-9).ceil() - 1.0) * step
        };
    }
    to.clamp(low, high)
}
/// How wide the satin along a single-line font's lines is, mm: as thin
/// as a satin is sewn.
const LINE_SATIN: f64 = 1.0;
/// A layer's name is no more of its words than this many characters.
const NAMED: usize = 24;
/// The fonts to pick from: how wide their popover's contents are, how
/// tall the list of them, and a row of it.
pub(crate) const FONTS_WIDE: f32 = 248.0;
const FONTS_TALL: f32 = 300.0;
const FONT_ROW: f32 = 28.0;
/// How tall the row under the fonts' window's list is that says how
/// many fonts are missing letters of the words tried; and how many of
/// the letters a font's missing its row says, the rest left at "…".
const LACKING_ROW: f32 = 28.0;
const LETTERS_SAID: usize = 4;
/// How much of its words' color a font's name is in where it's missing
/// letters of the words tried.
const QUIETER: f32 = 0.45;

/// A font to set words in: its family, and whether it's made for
/// embroidery (drawn in single lines, to be sewn along them).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Font {
    pub family: String,
    pub lines: bool,
}

/// The fonts there are to pick from, whatever their letters' case in
/// the order of their names: the computer's and Broidy's own. (Listed
/// once: finding the computer's takes a moment.)
pub fn fonts() -> &'static [Font] {
    static FONTS: OnceLock<Vec<Font>> = OnceLock::new();
    FONTS.get_or_init(|| listed(document::fonts().families(), document::line_fonts()))
}

/// The fonts to pick from, of the families there are, `lines` being
/// the ones drawn in single lines: each once, in the order of their
/// names whatever their letters' case. Not the ones whose names begin
/// with a dot: the system's own, kept out of sight by it (the Mac has
/// the pieces of its own font so: one of numbers alone, one for each
/// other script), which no program lists. Lettering that's set in one
/// is still set and sewn in it.
fn listed(mut families: Vec<String>, lines: &[String]) -> Vec<Font> {
    families.retain(|family| !family.starts_with('.'));
    families.sort_by_key(|family| family.to_lowercase());
    families.dedup();
    (families.into_iter())
        .map(|family| Font {
            lines: lines.contains(&family),
            family,
        })
        .collect()
}

/// A plain font for lettering, whatever fonts there are: the first
/// there is of the ones liked, or else the first there is. None, with
/// no fonts at all.
pub fn usual_font() -> Option<&'static str> {
    let fonts = fonts();
    LIKED
        .iter()
        .find_map(|liked| fonts.iter().find(|font| font.family.eq_ignore_ascii_case(liked)))
        .or(fonts.first())
        .map(|font| font.family.as_str())
}

/// Whether a font is one made for embroidery: drawn in single lines.
pub fn is_line_font(family: &str) -> bool {
    (document::line_fonts().iter()).any(|lines| lines.eq_ignore_ascii_case(family))
}

/// How tall a font's capitals are, as a share of its size: words are
/// set by the height of their capitals, and the engine by the size of
/// their font. (Measured once for each font.)
pub(crate) fn capitals(family: &str) -> f64 {
    static KNOWN: OnceLock<Mutex<HashMap<String, f64>>> = OnceLock::new();
    let known = KNOWN.get_or_init(Default::default);
    if let Some(&tall) = known.lock().unwrap_or_else(|e| e.into_inner()).get(family) {
        return tall;
    }
    let tall = text::capitals(family, document::fonts());
    (known.lock().unwrap_or_else(|e| e.into_inner())).insert(family.to_string(), tall);
    tall
}

/// To a millionth: what a size worked out from another comes to.
fn tidy(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

/// How tall a lettering's capitals are, mm, before they're stretched.
pub fn height(lettering: &Lettering) -> f64 {
    tidy(lettering.size * capitals(&lettering.font))
}

/// The least a lettering's Tracking is set to on its rail, mm: its
/// letters as much closer as half the height of its capitals (to a
/// tenth; and by 1 mm at the least). A font may set its letters well
/// apart (College leaves a seventh of its capitals' height between
/// two), and that room grows with the letters: a millimetre closer,
/// which was the least there was, is next to nothing of tall capitals.
/// Half their height brings letters to touch, and into one another.
pub fn closest(lettering: &Lettering) -> f64 {
    -((height(lettering) * 5.0).ceil() / 10.0).max(1.0)
}

/// The most a lettering's Tracking is set to on its rail, mm: its
/// letters as much further apart as its capitals are tall (to a tenth;
/// and by 5 mm at the least, which was the most there was whatever the
/// size, and little of tall capitals).
pub fn furthest(lettering: &Lettering) -> f64 {
    ((height(lettering) * 10.0).ceil() / 10.0).max(5.0)
}

/// Sets a lettering so its capitals are so tall, mm.
pub fn set_height(lettering: &mut Lettering, tall: f64) {
    lettering.size = tall / capitals(&lettering.font);
}

/// How far apart a lettering's lines are, as so many times the height
/// of its capitals.
pub fn leading(lettering: &Lettering) -> f64 {
    tidy(lettering.line_spacing / capitals(&lettering.font))
}

/// Sets a lettering's lines so many times the height of its capitals
/// apart.
pub fn set_leading(lettering: &mut Lettering, leading: f64) {
    lettering.line_spacing = leading * capitals(&lettering.font);
}

/// Sets a lettering in another font, its capitals as tall and its lines
/// as far apart as they were.
pub fn set_font(lettering: &mut Lettering, family: &str) {
    let (tall, apart) = (height(lettering), leading(lettering));
    lettering.font = family.to_string();
    set_height(lettering, tall);
    set_leading(lettering, apart);
}

/// What lettering is called among the layers: its first line, cut
/// short.
pub fn name_of(words_set: &str) -> String {
    let line = words_set.lines().next().unwrap_or_default().trim();
    if line.is_empty() {
        return words().text.to_string();
    }
    if line.chars().count() > NAMED {
        let cut: String = line.chars().take(NAMED).collect();
        return format!("{cut}…");
    }
    line.to_string()
}

/// The stitch lettering's letters are sewn in, of the three the panel
/// has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Satin,
    Fill,
    Run,
}

impl Kind {
    const ALL: [Kind; 3] = [Kind::Satin, Kind::Fill, Kind::Run];
}

/// Which of the three an object is sewn in: none, of another kind.
pub fn kind_of(object: &Object) -> Option<Kind> {
    match object.stitch {
        Stitch::Satin(_) => Some(Kind::Satin),
        Stitch::Fill(_) => Some(Kind::Fill),
        Stitch::Run(_) => Some(Kind::Run),
        _ => None,
    }
}

/// Whether lettering's letters are single lines, to be sewn along: in a
/// font made for embroidery, or with no outline that goes round
/// anything.
fn in_lines(object: &Object) -> bool {
    let made = (object.lettering.as_ref()).is_some_and(|lettering| is_line_font(&lettering.font));
    made || !object.path.subpaths.iter().any(|line| line.closed)
}

/// Sews lettering's letters in one of the three kinds, set as that kind
/// usually is: one sewn so already stays as it's set. A satin goes
/// across each stroke of a letter, however wide it is there; along a
/// single-line font's lines it's as thin as a satin is sewn, and what
/// would fill them is a running stitch along them, with nothing in
/// them to fill.
pub fn sew_as(object: &mut Object, kind: Kind) {
    let fills = in_lines(object) && kind == Kind::Fill;
    let kind = if fills { Kind::Run } else { kind };
    if kind_of(object) != Some(kind) {
        sew_anew(object, kind);
    }
}

/// Sews lettering's letters in one of the three kinds, set as that kind
/// usually is, whatever it was sewn in (see [`sew_as`]).
fn sew_anew(object: &mut Object, kind: Kind) {
    let lines = in_lines(object);
    let kind = if lines && kind == Kind::Fill { Kind::Run } else { kind };
    object.stitch = match (kind, lines) {
        (Kind::Satin, true) => Stitch::Satin(SatinStitch::of_width(LINE_SATIN)),
        // (Its strokes straight pieces that meet on straight cuts,
        // none fanned round a corner.)
        (Kind::Satin, false) => Stitch::Satin(SatinStitch {
            corners: SatinCorners::Divided,
            ..SatinStitch::auto()
        }),
        (Kind::Fill, _) => Stitch::Fill(FillStitch::default()),
        (Kind::Run, joined) => Stitch::Run(RunStitch {
            joined,
            ..RunStitch::default()
        }),
    };
}

/// Has the outline of an object's lettering made anew, where it is (see
/// [`text::reset`]), sewn as it was: a satin along a single-line font's
/// lines stays that satin. (The engine sews such lines as a running
/// stitch, in place of whatever would cover a shape.) False, where
/// there's nothing to sew of it as it's set.
pub fn reset(object: &mut Object) -> bool {
    let satin = match &object.stitch {
        Stitch::Satin(_) if in_lines(object) => Some(object.stitch.clone()),
        _ => None,
    };
    if text::reset(object, document::fonts()).is_err() {
        return false;
    }
    if let Some(satin) = satin
        && in_lines(object)
    {
        object.stitch = satin;
    }
    true
}

/// Sets an object's lettering otherwise, and has its outline made anew
/// where it is; it's called by its words. What its placement had made
/// of its size is the lettering's own first (see
/// [`Lettering::take_size`]), so that's what is set. False, with the
/// object as it was, where it isn't lettering, nothing of it is any
/// different, or there's nothing to sew of it that way (no words, a
/// font that isn't there).
pub fn set_again(object: &mut Object, edit: &impl Fn(&mut Lettering)) -> bool {
    let before = object.clone();
    let Some(lettering) = object.lettering.as_mut() else {
        return false;
    };
    lettering.take_size();
    let was = lettering.clone();
    edit(lettering);
    let none = lettering.text.trim().is_empty();
    if none || *lettering == was || !reset(object) {
        *object = before;
        return false;
    }
    if let Some(lettering) = &object.lettering {
        object.name = name_of(&lettering.text);
    }
    true
}

/// Sets an object's lettering in another font. Changed to one made for
/// embroidery, a satin or a fill of it is a running stitch along its
/// lines; changed back from one to a font of outlines, that running
/// stitch is a satin. (A running stitch chosen for a font of outlines
/// stays, in another of them.) Between a font of lines and one of
/// outlines, its stitch is set as its kind usually is for the font it's
/// in now: a satin along lines isn't a satin across strokes.
pub fn set_font_of(object: &mut Object, family: &str) -> bool {
    let was = kind_of(object);
    let was_lines = (object.lettering.as_ref()).is_some_and(|lettering| is_line_font(&lettering.font));
    if !set_again(object, &|lettering| set_font(lettering, family)) {
        return false;
    }
    let lines = is_line_font(family);
    match kind_after(was, was_lines, lines).or(was) {
        Some(kind) if was_lines != lines => sew_anew(object, kind),
        Some(kind) => sew_as(object, kind),
        None => {}
    }
    true
}

/// Sets an object's lettering as another is set, in what the fonts'
/// window sets: its words, its font, bold and slanted or not, its
/// size and the room between its letters and between its lines. Where
/// it is, what it stands on and the rest stay its own. In another font,
/// its stitch follows as [`set_font_of`] has it. False, with the object
/// as it was, where nothing of that is any different or there's nothing
/// to sew of it so.
pub fn set_as(object: &mut Object, set: &Lettering) -> bool {
    let was = kind_of(object);
    let font_was = object.lettering.as_ref().map(|lettering| lettering.font.clone());
    let edit = |lettering: &mut Lettering| {
        lettering.reword(&set.text);
        lettering.font = set.font.clone();
        (lettering.bold, lettering.italic) = (set.bold, set.italic);
        lettering.size = set.size;
        lettering.letter_spacing = set.letter_spacing;
        lettering.line_spacing = set.line_spacing;
    };
    if !set_again(object, &edit) {
        return false;
    }
    if font_was.as_deref() == Some(set.font.as_str()) {
        return true;
    }
    let was_lines = font_was.is_some_and(|font| is_line_font(&font));
    let lines = is_line_font(&set.font);
    match kind_after(was, was_lines, lines).or(was) {
        Some(kind) if was_lines != lines => sew_anew(object, kind),
        Some(kind) => sew_as(object, kind),
        None => {}
    }
    true
}

/// The kind lettering sewn as `was` is sewn in once its font is
/// changed: from one of single lines or not (`was_lines`) to one of
/// them or not (`lines`). None: as it's sewn.
fn kind_after(was: Option<Kind>, was_lines: bool, lines: bool) -> Option<Kind> {
    match was {
        Some(Kind::Satin | Kind::Fill) if lines => Some(Kind::Run),
        Some(Kind::Run) if was_lines && !lines => Some(Kind::Satin),
        _ => None,
    }
}

/// Puts an object's lettering along a line that was drawn (the first
/// of `path`'s): where the line lies, from its start, on a straight
/// baseline no more. Along an open line it starts where the line does.
/// Lettering that was turned over still reads as in a mirror, on the
/// line as it lies. False, with the object as it was, where it isn't
/// lettering or the line has no length.
pub fn put_along(object: &mut Object, path: &Path) -> bool {
    let before = object.clone();
    let Some(first) = path.subpaths.iter().find(|line| !line.segments.is_empty()) else {
        return false;
    };
    let Some(lettering) = object.lettering.as_mut() else {
        return false;
    };
    lettering.take_size();
    let mut line = Path {
        subpaths: vec![first.clone()],
    };
    let mirrored = lettering.placement.determinant() < 0.0;
    lettering.placement = Transform::IDENTITY;
    if mirrored {
        // (Set along the line turned over, and turned over with it.)
        let over = Transform::scale(-1.0, 1.0).about(line.tight_bounds().center());
        line = line.transformed(over);
        lettering.placement = over;
    }
    if !first.closed {
        lettering.align = Align::Start;
    }
    lettering.baseline = Baseline::Along {
        line,
        start: 0.0,
        end: None,
        flip: false,
    };
    if !reset(object) || object.path.tight_bounds().is_empty() {
        *object = before;
        return false;
    }
    true
}

/// Takes an object's lettering off its path (or its arc): on a straight
/// line again, its middle where it was. False, with the object as it
/// was, of what's straight already.
pub fn straighten(object: &mut Object) -> bool {
    let before = object.clone();
    let middle = object.path.tight_bounds().center();
    let Some(lettering) = object.lettering.as_mut() else {
        return false;
    };
    if lettering.baseline == Baseline::Level {
        return false;
    }
    lettering.take_size();
    lettering.baseline = Baseline::Level;
    if !reset(object) {
        *object = before;
        return false;
    }
    let now = object.path.tight_bounds().center();
    object.transform(Transform::translate(middle - now));
    true
}

/// Where along its line lettering is set from, as the engine has it:
/// its room on the line is from `start` to `end` (0 to 1 of the line's
/// length; round a closed line, on past where it closes), and it's set
/// from the room's start, its middle or its end, as it's aligned. With
/// no end (or, on an open line, one that isn't past the start), the
/// start is where it's aligned to. On the line's other side, the same
/// places are as far from its other end.
pub fn along_start(start: f64, end: Option<f64>, align: Align, closed: bool, flip: bool) -> f64 {
    let from = start.clamp(0.0, 1.0);
    let room = end
        .map(|end| end.clamp(0.0, 1.0) - from)
        .map_or(0.0, |room| if closed { room.rem_euclid(1.0) } else { room.max(0.0) });
    let to = match align {
        Align::Start => from,
        Align::Middle => from + room / 2.0,
        Align::End => from + room,
    };
    let to = if closed { to.rem_euclid(1.0) } else { to };
    if flip { 1.0 - to } else { to }
}

/// The room on its line of lettering that's set from `start` (as the
/// engine has it), where nothing more is known of it: from there, with
/// no end.
fn room_of(start: f64, flip: bool) -> (f64, Option<f64>) {
    let to = start.clamp(0.0, 1.0);
    (if flip { 1.0 - to } else { to }, None)
}

/// How the next words put on the cloth are set, and the stitch their
/// letters are sewn in.
#[derive(Clone, Debug, PartialEq)]
pub struct Next {
    /// Set at the origin, neither moved nor turned: they're put where
    /// they're asked for.
    pub set: Lettering,
    pub kind: Kind,
}

impl Next {
    /// Words as they're set to begin with: in the usual font, bold,
    /// their capitals 8 mm tall, their lines centred, in satin. None,
    /// with no font to set them in.
    pub fn usual() -> Option<Next> {
        let family = usual_font()?;
        let mut set = Lettering::new(WORDS, family, 10.0);
        set_height(&mut set, TALL);
        set_leading(&mut set, LEADING);
        set.letter_spacing = TRACKING;
        set.bold = true;
        Some(Next { set, kind: Kind::Satin })
    }

    /// A lettering sewn as the next words are to be, in `thread`: in a
    /// single-line font, along its lines. None, with nothing of it to
    /// sew.
    pub fn object(&self, lettering: Lettering, thread: Color) -> Option<Object> {
        let mut object = text::object(lettering, document::fonts(), thread).ok()?;
        if object.path.tight_bounds().is_empty() {
            return None;
        }
        sew_as(&mut object, self.kind);
        object.name = name_of(&object.lettering.as_ref()?.text);
        Some(object)
    }

    /// The next words as an object, the middle of their letters at
    /// `at`, mm. None, of no words.
    pub fn at(&self, at: Point, thread: Color) -> Option<Object> {
        if self.set.text.trim().is_empty() {
            return None;
        }
        let mut object = self.object(self.set.clone(), thread)?;
        object.transform(Transform::translate(at - object.path.tight_bounds().center()));
        Some(object)
    }

    /// So set, saying `words`, where they're typed onto the cloth: the
    /// place a caret stands before any of them is typed is `at`, mm,
    /// as far above it as below. Lines that are centred are centred on
    /// that place, then; lines that start at their left start there.
    pub fn set_at(&self, words: &str, at: Point) -> Option<Lettering> {
        let mut lettering = self.set.clone();
        lettering.text = String::new();
        lettering.placement = Transform::IDENTITY;
        let start = *text::carets(&lettering, document::fonts()).ok()?.first()?;
        lettering.placement = Transform::translate(at - (start.foot + start.head) / 2.0);
        lettering.text = words.to_string();
        Some(lettering)
    }

    /// The next words as they're set, but along a line that was drawn:
    /// on `baseline` (see [`text::baseline_at`]), from where it starts,
    /// the line where it lies.
    pub fn set_along(&self, words: &str, baseline: &Baseline) -> Lettering {
        let mut lettering = self.set.clone();
        lettering.text = words.to_string();
        lettering.placement = Transform::IDENTITY;
        lettering.align = Align::Start;
        lettering.baseline = baseline.clone();
        lettering
    }

    /// What's typed onto the cloth begins as: the words typed for the
    /// next ones in the panel, where some were; none, until then (they're
    /// typed where they go).
    pub fn begun(&self) -> &str {
        let words = self.set.text.trim();
        if words == WORDS { "" } else { words }
    }

    /// Set from now on as a lettering that's just been set is: all but
    /// what it says, where it is, the path it's on and the room before
    /// single letters of it.
    fn follow(&mut self, object: &Object) {
        let Some(lettering) = &object.lettering else {
            return;
        };
        let mut set = lettering.clone();
        set.take_size();
        set.text = std::mem::take(&mut self.set.text);
        set.placement = Transform::IDENTITY;
        set.kerning.clear();
        set.links.clear();
        if matches!(set.baseline, Baseline::Along { .. }) {
            set.baseline = Baseline::Level;
        }
        self.set = set;
    }

    /// The next words in another font: as [`set_font_of`] changes the
    /// stitch of lettering there is.
    fn set_font(&mut self, family: &str) {
        let was_lines = is_line_font(&self.set.font);
        set_font(&mut self.set, family);
        if let Some(kind) = kind_after(Some(self.kind), was_lines, is_line_font(family)) {
            self.kind = kind;
        }
    }

    /// The next words set as another lettering is, in what the fonts'
    /// window sets (see [`set_as`]).
    fn set_as(&mut self, set: &Lettering) {
        self.set_font(&set.font);
        self.set.text = set.text.clone();
        (self.set.bold, self.set.italic) = (set.bold, set.italic);
        self.set.size = set.size;
        self.set.letter_spacing = set.letter_spacing;
        self.set.line_spacing = set.line_spacing;
    }

    /// The next words sewn in a kind: what would fill a single-line
    /// font's lines is a running stitch along them.
    fn sew_as(&mut self, kind: Kind) {
        let lines = is_line_font(&self.set.font);
        self.kind = if lines && kind == Kind::Fill { Kind::Run } else { kind };
    }
}

/// What the panel has to say to the cloth, where the Type tool works.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OnCloth {
    /// How the next words typed there are set: none, as they're set to
    /// begin with.
    pub next: Option<Next>,
    /// The lettering in hand waits for the path it's to go on: the next
    /// thing the Type tool clicks.
    pub picking_path: bool,
    /// The words of the lettering in hand are being typed in the
    /// panel: a click on the cloth is done typing them, not a place for
    /// other words.
    pub typing: bool,
}

/// Which fonts the font picker lists: all there are, only the ones made
/// for embroidery (single lines, sewn as a running stitch), or only the
/// others (outlines, sewn as satin).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum FontKinds {
    #[default]
    All,
    Run,
    Satin,
}

impl FontKinds {
    const EACH: [FontKinds; 3] = [FontKinds::All, FontKinds::Run, FontKinds::Satin];

    fn takes(self, font: &Font) -> bool {
        match self {
            FontKinds::All => true,
            FontKinds::Run => font.lines,
            FontKinds::Satin => !font.lines,
        }
    }
}

/// The fonts of a kind whose family has what's searched for in it,
/// whatever its letters' case.
fn found<'a>(fonts: &'a [Font], kinds: FontKinds, search: &str) -> Vec<&'a Font> {
    let wanted = search.trim().to_lowercase();
    (fonts.iter())
        .filter(|font| kinds.takes(font) && (wanted.is_empty() || font.family.to_lowercase().contains(&wanted)))
        .collect()
}

/// What the fonts' window leaves out of its list: the fonts missing
/// letters of the words tried (each with the ones it's missing), unless
/// they're `shown`. The one tried is listed either way.
pub(crate) struct Lacking<'a> {
    pub fonts: &'a HashMap<String, Vec<String>>,
    pub shown: &'a mut bool,
}

/// The popover of fonts, under the font's button: found by typing some
/// of a family's name, all of them or only those of a kind. Each is
/// named in the font itself, once its name is set in it (see
/// [`font_samples`]): until then, and where the font hasn't the letters
/// of its own name, in the app's letters.
#[derive(Default)]
pub(crate) struct FontPicker {
    open: bool,
    search: String,
    /// Stays as it was set from one opening to the next.
    kinds: FontKinds,
    /// The font in use is still to be brought in sight.
    settle: bool,
    /// The names in their own fonts, as pictures to paint: of the fonts
    /// that have been in sight since it opened, for a screen as sharp
    /// as this.
    names: HashMap<String, egui::TextureHandle>,
    sharp: f32,
    /// The families whose rows were last painted in their own font.
    own: Vec<String>,
    /// How far down the list was scrolled, as it was last drawn.
    scrolled: f32,
    /// An arrow has gone on through the list since the pointer last
    /// moved: no row is lit for the pointer's being over it. And where
    /// the pointer was, as the list was last drawn.
    keyed: bool,
    pointer: Option<egui::Pos2>,
    /// The row the keys were in, as the list was last drawn.
    focused: Option<egui::Id>,
}

impl FontPicker {
    /// The popover, while it's open: `button` opens and closes it.
    /// `chosen` is the family checked in it. Gives the family picked,
    /// when one is: it has closed by then.
    /// It hangs under the button as far as `right`, the right of the
    /// row the button is in.
    fn show(&mut self, button: &Response, chosen: &str, right: f32) -> Option<String> {
        if button.clicked() {
            self.open = !self.open;
            if self.open {
                self.opened(&button.ctx);
            }
        }
        if !self.open {
            self.shut();
            return None;
        }
        let ctx = button.ctx.clone();
        let mut open = true;
        let mut picked = None;
        let frame = egui::Frame::popup(&ctx.global_style())
            .inner_margin(egui::Margin::same(12))
            .corner_radius(theme::TILE);
        let mut under = button.clone();
        under.interact_rect.max.x = right;
        let shown = egui::Popup::from_response(&under)
            .open_bool(&mut open)
            .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
            .align(egui::RectAlign::BOTTOM_END)
            .gap(4.0)
            .frame(frame)
            .show(|ui| picked = self.contents(ui, chosen, None, false, None));
        let away = shown.is_some_and(|shown| shown.response.clicked_elsewhere()) && !button.clicked();
        if !open || away || picked.is_some() {
            self.open = false;
            self.shut();
        }
        picked
    }

    /// Opened, here or in the fonts' window: nothing's searched for,
    /// the font in use is to be brought in sight, and all the fonts'
    /// names are set in their own fonts from now, the ones in sight
    /// first.
    pub(crate) fn opened(&mut self, ctx: &egui::Context) {
        self.search.clear();
        self.settle = true;
        (self.keyed, self.focused) = (false, None);
        let all = fonts().iter().map(|font| (font.family.as_str(), font.lines));
        font_samples::ask(ctx, all, FONT_ROW);
    }

    /// The font in use is to be brought in sight again, in the middle:
    /// where the fonts listed are others than they were.
    pub(crate) fn settle_again(&mut self) {
        self.settle = true;
    }

    /// Shut, it keeps none of the pictures it painted.
    pub(crate) fn shut(&mut self) {
        self.open = false;
        self.names.clear();
        self.own.clear();
    }

    /// The families whose rows are painted in their own font: none,
    /// with the list shut.
    fn in_their_own(&self) -> Vec<String> {
        match self.open {
            true => self.own.clone(),
            false => Vec::new(),
        }
    }

    /// A font's name in the font itself, to paint in its row: none
    /// until it's set, or where the font has no letters for it.
    fn name(&mut self, ctx: &egui::Context, font: &Font) -> Option<egui::TextureHandle> {
        if let Some(name) = self.names.get(&font.family) {
            return Some(name.clone());
        }
        let Known::Set(sample) = font_samples::known(ctx, &font.family, font.lines, FONT_ROW) else {
            return None;
        };
        let name = ctx.load_texture(
            format!("font {}", font.family),
            font_samples::picture(&sample),
            egui::TextureOptions::LINEAR,
        );
        self.names.insert(font.family.clone(), name.clone());
        Some(name)
    }

    /// The search, the kinds and the list, `chosen` checked in it: gives
    /// the family pressed. The list is as tall as there's room for
    /// under the font's box, or `tall`, where it's given (the fonts'
    /// window has it so). With `arrows`, the Up and Down keys are the
    /// list's: each press gives the family over or under the one
    /// chosen, among the ones listed (from the first of them, or the
    /// last, where the one chosen isn't among them; no further than
    /// either), and the list is scrolled as far as has it in sight. The
    /// fonts' window has them so, where a press only tries a font out;
    /// under the font's box, where a font given is the font chosen and
    /// the list goes, they're not.
    /// With `lacking` (the fonts' window's), the fonts missing letters
    /// of the words tried are left out of the list, but for the one
    /// chosen, unless they're shown; under the list, while there are
    /// some besides that one, a row says how many and has the button
    /// that shows them, marked, or leaves them out again. The list is
    /// that much shorter then, and the arrows go through the ones
    /// listed.
    pub(crate) fn contents(
        &mut self,
        ui: &mut Ui,
        chosen: &str,
        tall: Option<f32>,
        arrows: bool,
        lacking: Option<Lacking<'_>>,
    ) -> Option<String> {
        let colors = theme::palette(ui.ctx());
        let said = words();
        // (Taken before the search has them: in a field of one line
        // they'd only take its caret to an end of it.)
        let stepped = match arrows {
            true => ui.input_mut(|input| {
                let pressed =
                    |input: &mut egui::InputState, key| input.count_and_consume_key(egui::Modifiers::NONE, key);
                pressed(input, egui::Key::ArrowDown) as isize - pressed(input, egui::Key::ArrowUp) as isize
            }),
            false => 0,
        };
        // One light in the list, where the arrows are: the row they've
        // gone to. Not the one the pointer was left over, until it
        // moves again; nor the one last pressed, which had the keys.
        let pointer = ui.input(|input| input.pointer.latest_pos());
        if std::mem::replace(&mut self.pointer, pointer) != pointer {
            self.keyed = false;
        }
        if stepped != 0 {
            self.keyed = true;
            if let Some(row) = self.focused.take() {
                ui.memory_mut(|memory| memory.surrender_focus(row));
            }
        }
        ui.set_width(FONTS_WIDE);
        ui.spacing_mut().item_spacing = vec2(0.0, 8.0);
        let (search, kinds) = (self.search.clone(), self.kinds);
        widgets::search_field(
            ui,
            "font-search",
            &mut self.search,
            said.search_fonts,
            FONTS_WIDE,
            colors.popover,
        );
        let names = [said.all_fonts, said.kind_name("run"), said.kind_name("satin")];
        let mut place = FontKinds::EACH.iter().position(|each| *each == kinds).unwrap_or(0);
        if widgets::segmented(ui, "font-kinds", &names, &mut place, FONTS_WIDE) {
            self.kinds = FontKinds::EACH[place];
        }
        // (Searched or sorted otherwise, the list starts from its top.)
        let from_top = search != self.search || kinds != self.kinds;
        let (line, _) = ui.allocate_exact_size(vec2(FONTS_WIDE, 1.0), Sense::hover());
        ui.painter()
            .hline(line.x_range(), line.center().y, Stroke::new(1.0, colors.divider));

        // Of the ones searched for and of the kind, the ones missing
        // letters of the words tried are listed only where they're shown
        // (or it's the one chosen); how many there are besides that one
        // is said under the list.
        let (missing, shown) = match lacking {
            Some(lacking) => (Some(lacking.fonts), Some(lacking.shown)),
            None => (None, None),
        };
        let lacks = |font: &Font| missing.and_then(|missing| missing.get(&font.family));
        let showing = shown.as_deref().is_some_and(|shown| *shown);
        let is_chosen = |font: &Font| font.family.eq_ignore_ascii_case(chosen);
        let mut listed = found(fonts(), self.kinds, &self.search);
        let besides = (listed.iter())
            .filter(|font| lacks(font).is_some() && !is_chosen(font))
            .count();
        listed.retain(|font| showing || lacks(font).is_none() || is_chosen(font));
        let said_under = besides > 0 && shown.is_some();
        let tall = tall.unwrap_or_else(|| {
            FONTS_TALL
                .min(ui.ctx().content_rect().height() - 200.0)
                .max(3.0 * FONT_ROW)
        }) - if said_under {
            LACKING_ROW + ui.spacing().item_spacing.y
        } else {
            0.0
        };
        let mut area = egui::ScrollArea::vertical()
            .id_salt("fonts")
            .max_height(tall)
            .auto_shrink([false, false]);
        // The row the arrows went to, of the ones listed.
        let row = (listed.iter()).position(|font| font.family.eq_ignore_ascii_case(chosen));
        let went = (stepped != 0 && !listed.is_empty()).then(|| {
            let last = listed.len() as isize - 1;
            match row {
                Some(row) => (row as isize + stepped).clamp(0, last) as usize,
                None if stepped > 0 => 0,
                None => last as usize,
            }
        });
        if self.settle {
            // The font in use, where it's among them, in the middle.
            let row = (listed.iter()).position(|font| font.family.eq_ignore_ascii_case(chosen));
            let middle = (row.unwrap_or(0) as f32 + 0.5) * FONT_ROW;
            area = area.vertical_scroll_offset((middle - tall / 2.0).max(0.0));
            self.settle = ui.is_sizing_pass();
        } else if from_top {
            area = area.vertical_scroll_offset(0.0);
        } else if let Some(went) = went {
            // Scrolled no more than has that row in sight.
            let (top, foot) = (went as f32 * FONT_ROW, (went + 1) as f32 * FONT_ROW);
            if top < self.scrolled {
                area = area.vertical_scroll_offset(top);
            } else if foot > self.scrolled + tall {
                area = area.vertical_scroll_offset(foot - tall);
            }
        }
        // (On a screen that's sharper or less sharp than the one they
        // were painted for, the names are painted again.)
        let sharp = ui.ctx().pixels_per_point();
        if std::mem::replace(&mut self.sharp, sharp) != sharp {
            self.names.clear();
        }
        self.own.clear();
        self.focused = None;
        let mut picked = (went.filter(|went| Some(*went) != row)).map(|went| listed[went].family.clone());
        ui.allocate_ui(vec2(FONTS_WIDE, tall), |ui| {
            ui.set_min_size(vec2(FONTS_WIDE, tall));
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let shown = area.show_rows(ui, FONT_ROW, listed.len(), |ui, rows| {
                ui.set_width(FONTS_WIDE);
                // (The ones in sight are asked for from the last up,
                // for the first of them to be the next set.)
                let mut names: Vec<_> = (listed[rows.clone()].iter().rev())
                    .map(|font| self.name(ui.ctx(), font))
                    .collect();
                names.reverse();
                for (font, name) in listed[rows].iter().zip(names) {
                    let on = font.family.eq_ignore_ascii_case(chosen);
                    if name.is_some() {
                        self.own.push(font.family.clone());
                    }
                    let shows = Shows {
                        chosen: on,
                        lit: arrows && on,
                        pointed: !self.keyed,
                        missing: lacks(font).map(Vec::as_slice),
                    };
                    let row = font_row(ui, font, name.as_ref(), shows);
                    if row.has_focus() {
                        self.focused = Some(row.id);
                    }
                    if row.clicked() {
                        picked = Some(font.family.clone());
                    }
                }
            });
            self.scrolled = shown.state.clamped_offset().y;
        });
        if let Some(shown) = shown.filter(|_| said_under)
            && lacking_row(ui, besides, *shown)
        {
            *shown = !*shown;
            self.settle = true;
        }
        picked
    }
}

/// Under the fonts' window's list, while some of the fonts there are
/// missing letters of the words tried: how many (quiet, at the left),
/// and at the right a quiet capsule that shows them in the list, or
/// leaves them out again, as they're `shown`. Gives whether it was
/// pressed.
fn lacking_row(ui: &mut Ui, count: usize, shown: bool) -> bool {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let (row, _) = ui.allocate_exact_size(vec2(FONTS_WIDE, LACKING_ROW), Sense::hover());
    let (word, told) = match shown {
        false => (said.show_lacking, said.show_fonts_lacking),
        true => (said.hide_lacking, said.hide_fonts_lacking),
    };
    let mut right = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(row)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    let pressed = widgets::capsule_told(&mut right, word, told, false, true).clicked();
    let room = right.min_rect().left() - row.left() - 8.0;
    let line = said.fonts_lacking(count);
    let galley = widgets::fitted(ui, &line, theme::regular(12.0), colors.text_secondary, room);
    let at = pos2(row.left() + 2.0, row.center().y - galley.size().y / 2.0);
    let words_rect = Rect::from_min_size(at, galley.size());
    ui.painter().galley(at, galley, colors.text_secondary);
    let told = ui.interact(words_rect, ui.scope_id().with("fonts-lacking"), Sense::hover());
    told.widget_info(|| WidgetInfo::labeled(Role::Label, true, &line));
    pressed
}

/// The letters of the words tried a font's missing, as its row says
/// them: the first few, apart, and "…" for the rest.
fn letters_said(missing: &[String]) -> String {
    let mut said: Vec<&str> = missing.iter().map(String::as_str).collect();
    if said.len() > LETTERS_SAID {
        said.truncate(LETTERS_SAID - 1);
        said.push("…");
    }
    said.join(" ")
}

/// How a font's row in the list is shown: `chosen`, it's the one in use
/// and checked; `lit`, it's on the accent's wash (the one tried in the
/// fonts' window, where the arrows go from row to row); not `pointed`,
/// the pointer over it doesn't darken it; and with `missing`, the
/// letters of the words tried in the fonts' window it hasn't got.
struct Shows<'a> {
    chosen: bool,
    lit: bool,
    pointed: bool,
    missing: Option<&'a [String]>,
}

/// A font, to pick: its family, in the font itself where `own` has it
/// so (a picture of its name as tall as the row, painted in the color
/// of the words; made narrower, whole, where it's wider than its room);
/// after it, a line of stitches where it's one made for embroidery; and
/// at the row's right, a check where it's the one in use. One missing
/// letters of the words tried has its name quieter, and the letters it
/// hasn't at its right, before any check.
fn font_row(ui: &mut Ui, font: &Font, own: Option<&egui::TextureHandle>, shows: Shows<'_>) -> Response {
    let Shows {
        chosen,
        lit,
        pointed,
        missing,
    } = shows;
    let colors = theme::palette(ui.ctx());
    let said = words();
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), FONT_ROW), Sense::click());
    let family = font.family.clone();
    response.widget_info(move || WidgetInfo::selected(Role::Button, true, chosen, &family));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let corners = CornerRadius::same(6);
    if lit {
        ui.painter().rect_filled(rect, corners, colors.accent_wash_soft());
    }
    if response.is_pointer_button_down_on() {
        ui.painter().rect_filled(rect, corners, colors.pressed_fill());
    } else if (response.hovered() && pointed) || response.has_focus() {
        ui.painter().rect_filled(rect, corners, colors.quiet_fill());
    }
    let weight = if chosen { SEMIBOLD } else { MEDIUM };
    // The letters it's missing, at the right before any check, and its
    // name the quieter for them.
    let end = rect.right() - if chosen { 24.0 } else { 0.0 };
    let letters = missing.map(|missing| {
        let shown = letters_said(missing);
        let galley = (ui.painter()).layout_no_wrap(shown, theme::font(12.0, MEDIUM), colors.text_secondary);
        let at = pos2(end - 8.0 - galley.size().x, rect.center().y - galley.size().y / 2.0);
        (galley, at)
    });
    let ink = match missing {
        Some(_) => colors.text.gamma_multiply(QUIETER),
        None => colors.text,
    };
    let room =
        (letters.as_ref()).map_or(end, |(_, at)| at.x - 4.0) - rect.left() - 8.0 - if font.lines { 30.0 } else { 0.0 };
    let after = if let Some(own) = own {
        let sharp = ui.ctx().pixels_per_point();
        let whole = own.size_vec2() / sharp;
        let fits = ((room - 8.0) / whole.x).min(1.0);
        // (On the screen's own points, for its letters to be sharp.)
        let on_points = |v: f32| (v * sharp).round() / sharp;
        let edge = font_samples::ROOM as f32 / sharp * fits;
        let at = pos2(
            on_points(rect.left() + 8.0 - edge),
            on_points(rect.center().y - whole.y * fits / 2.0),
        );
        let name = Rect::from_min_size(at, whole * fits);
        let all = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(own.id(), name, all, ink);
        name.right() - edge
    } else {
        let name = widgets::fitted(ui, &font.family, theme::font(13.0, weight), ink, room - 8.0);
        let at = pos2(rect.left() + 8.0, rect.center().y - name.size().y / 2.0);
        let after = at.x + name.size().x;
        ui.painter().galley(at, name, ink);
        after
    };
    if let (Some((galley, at)), Some(missing)) = (letters, missing) {
        let told = said.missing_letters(&missing.join(" "));
        let place = Rect::from_min_size(at, galley.size()).expand2(vec2(3.0, 4.0));
        ui.painter().galley(at, galley, colors.text_secondary);
        let note = ui.interact(place, response.id.with("missing"), Sense::hover());
        let named = told.clone();
        note.widget_info(move || WidgetInfo::labeled(Role::Label, true, &named));
        note.on_hover_text(told);
    }
    if font.lines {
        // A line of stitches: each a dash, with a gap before the next.
        let mark = Rect::from_min_size(pos2(after + 8.0, rect.center().y - 6.0), vec2(20.0, 12.0));
        let pen = Stroke::new(1.6, colors.accent);
        for dash in 0..3 {
            let from = mark.left() + 1.0 + dash as f32 * 7.0;
            ui.painter()
                .line_segment([pos2(from, mark.center().y), pos2(from + 4.0, mark.center().y)], pen);
        }
        let made = ui.interact(mark, response.id.with("made"), Sense::hover());
        made.widget_info(|| WidgetInfo::labeled(Role::Image, true, said.made_for_embroidery));
        made.on_hover_text(said.made_for_embroidery);
    }
    if chosen {
        let check = Rect::from_center_size(pos2(rect.right() - 14.0, rect.center().y), Vec2::splat(14.0));
        icons::paint(ui.painter(), Icon::Check, check, colors.accent);
    }
    response
}

/// The words as they're typed in the panel's field, while they're its
/// own to keep.
struct Typed {
    /// The lettering they're of: none, the next words.
    of: Option<ObjectId>,
    text: String,
    /// What that lettering said when the field last heard of it:
    /// changed since from somewhere else (gone back over, typed on the
    /// cloth), it's what the field has too.
    said: String,
}

/// Where on its path the lettering in hand has its room, as its words
/// read along it (0 where they'd begin at the path's start, 1 at its
/// end): kept with the design that's open while it's the panel's and
/// the brackets' on the cloth to say, since the lettering itself keeps
/// only where that leaves it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub of: ObjectId,
    pub start: f64,
    pub end: Option<f64>,
}

impl Room {
    /// Where the room ends, as it's shown: at the path's end, with no
    /// end of its own.
    pub fn ends(self) -> f64 {
        self.end.unwrap_or(1.0)
    }

    /// The middle of the room as it's shown: round a closed path, on
    /// from its start.
    pub fn middle(self, closed: bool) -> f64 {
        let room = self.ends() - self.start;
        let room = if closed && room < 0.0 {
            room.rem_euclid(1.0)
        } else {
            room.max(0.0)
        };
        let middle = self.start + room / 2.0;
        if closed { middle.rem_euclid(1.0) } else { middle }
    }

    /// The room started at another place. (Along an open path, it
    /// doesn't end before it starts.)
    pub fn started(self, at: f64, closed: bool) -> Room {
        let start = at.clamp(0.0, 1.0);
        let end = self.end.map(|end| if closed { end } else { end.max(start) });
        Room { start, end, ..self }
    }

    /// The room ended at another place: not before its start, along an
    /// open path.
    pub fn ended(self, at: f64, closed: bool) -> Room {
        let end = at.clamp(0.0, 1.0);
        Room {
            end: Some(if closed { end } else { end.max(self.start) }),
            ..self
        }
    }

    /// The room slid `by` so much of the path's length along it, as
    /// long as it was: no further than an end of an open path, and on
    /// round a closed one.
    pub fn slid(self, by: f64, closed: bool) -> Room {
        if closed {
            let round = |at: f64| at.rem_euclid(1.0);
            return Room {
                start: round(self.start + by),
                // (All the way round is still all the way round.)
                end: self.end.map(|end| if end + by == 1.0 { 1.0 } else { round(end + by) }),
                ..self
            };
        }
        let last = self.end.map_or(self.start, |end| end.max(self.start));
        let by = by.clamp(-self.start, (1.0 - last).max(0.0));
        Room {
            start: self.start + by,
            end: self.end.map(|end| end + by),
            ..self
        }
    }

    /// The same stretch of the path as the words read on its other
    /// side: from its other end.
    pub fn turned(self) -> Room {
        Room {
            start: (1.0 - self.ends()).clamp(0.0, 1.0),
            end: Some((1.0 - self.start).clamp(0.0, 1.0)),
            ..self
        }
    }
}

/// The room on its path of the lettering picked, where it's on one, and
/// whether the path goes back to its start: what's `kept` of it, while
/// that's still where the lettering is; else from where it's set, with
/// no end. It's what's kept from then on.
pub fn room_on(kept: &mut Option<Room>, picked: Option<ObjectId>, shown: &Lettering) -> Option<(Room, bool)> {
    let Baseline::Along { line, start, flip, .. } = &shown.baseline else {
        return None;
    };
    let closed = line.subpaths.first().is_some_and(|line| line.closed);
    let of = picked?;
    let still = kept.filter(|room| {
        room.of == of && (along_start(room.start, room.end, shown.align, closed, *flip) - start).abs() < 1e-6
    });
    let room = still.unwrap_or_else(|| {
        let (start, end) = room_of(*start, *flip);
        Room { of, start, end }
    });
    *kept = Some(room);
    Some((room, closed))
}

/// The Lettering panel, and what it keeps from one drawing to the next.
pub struct LetteringPanel {
    /// How the next words put on the cloth are set: made when they're
    /// first asked for (finding the fonts takes a moment).
    next: Option<Next>,
    /// A setting is being tried out with a slider: not yet a change to
    /// go back over.
    trying: bool,
    /// Words are being typed in the field: all of it is one change,
    /// once the keys leave it.
    wording: bool,
    typed: Option<Typed>,
    /// The field had the keys when it was last drawn, and where it was.
    keyed: bool,
    field: Rect,
    /// The lettering picked, when the panel was last drawn.
    picked: Option<ObjectId>,
    /// How tall what's typed in the field was when it was last drawn.
    field_tall: f32,
    /// The pair of letters whose kerning shows: the one before this
    /// character.
    pair: usize,
    fonts: FontPicker,
    /// The fonts' window, while it's open.
    browser: Option<FontBrowser>,
    threads: ThreadPicker,
    /// The thread new words are sewn in, as the app last said.
    thread: Color,
    /// The tool in hand, as the app last said.
    tool: Option<Tool>,
    /// What was asked for here that the app does: a thread to sew
    /// with, a color of one's own.
    asked: Option<Asked>,
    /// The lettering in hand waits for the path it's to go on: the
    /// next thing the Type tool clicks.
    picking_path: bool,
    /// It was told to wait just now: the Type tool is to be taken in
    /// hand.
    type_asked: bool,
}

impl Default for LetteringPanel {
    fn default() -> Self {
        LetteringPanel {
            next: None,
            trying: false,
            wording: false,
            typed: None,
            keyed: false,
            field: Rect::NOTHING,
            picked: None,
            field_tall: 0.0,
            pair: 1,
            fonts: FontPicker::default(),
            browser: None,
            threads: ThreadPicker::default(),
            thread: FIRST_THREAD,
            tool: None,
            asked: None,
            picking_path: false,
            type_asked: false,
        }
    }
}

/// The lettering in hand, and where its settings are set: in the
/// design, of the one that's picked, or here, of the next.
struct Hand<'a> {
    document: &'a mut Document,
    next: &'a mut Next,
    /// The lettering picked, where it's that one in hand.
    picked: Option<ObjectId>,
    unit: Unit,
    /// A setting was tried out with a slider at this drawing.
    tried: bool,
    /// Words typed in the field are still being tried out: they're a
    /// change of their own before anything else is tried.
    wording: bool,
}

impl Hand<'_> {
    /// The next words are set as the lettering picked is now.
    fn followed(&mut self) {
        if let Some(object) = self.picked.and_then(|id| self.document.design.object(id)) {
            self.next.follow(object);
        }
    }

    /// Tries a setting out: over and over, as a slider is dragged.
    fn adjust(&mut self, edit: impl Fn(&mut Lettering)) {
        if self.picked.is_none() {
            edit(&mut self.next.set);
            return;
        }
        if std::mem::take(&mut self.wording) {
            self.document.settle();
        }
        self.document.adjust_picked(|object| {
            set_again(object, &edit);
        });
        self.tried = true;
        self.followed();
    }

    /// Sets it otherwise: one change.
    fn change(&mut self, edit: impl Fn(&mut Lettering)) {
        if self.picked.is_none() {
            edit(&mut self.next.set);
            return;
        }
        self.document.change_picked(|object| {
            set_again(object, &edit);
        });
        self.followed();
    }

    /// A length to set, shown in the unit: to two places of a
    /// millimetre where its steps are finer than a tenth. `mm` is what
    /// it is, and what it comes set to (see [`slider_row`]).
    fn length(
        &mut self,
        ui: &mut Ui,
        title: &str,
        mm: (f64, f64),
        range: RangeInclusive<f64>,
        step: f64,
    ) -> Option<f64> {
        let (mm, usual) = mm;
        let places = if step < 0.1 { 2 } else { 1 };
        let shown = words().setting(mm, places, self.unit);
        slider_row(ui, title, mm, usual, range, step, &shown)
    }

    /// The radius of the circle the words stand round, to set: on a
    /// rail that goes on to where they're as good as straight again
    /// ([`RADII`]). `usual` is the radius an arc comes with.
    fn radius(&mut self, ui: &mut Ui, title: &str, mm: f64, usual: f64) -> Option<f64> {
        let shown = words().setting(mm, 1, self.unit);
        let scale = widgets::Scale {
            share: &radius_share,
            value: &radius_at,
            stepped: &radius_stepped,
        };
        slider_row_by(ui, title, mm, usual, &scale, &shown)
    }
}

impl LetteringPanel {
    /// How the next words put on the cloth are set, once they've been
    /// asked for.
    pub fn next(&self) -> Option<&Next> {
        self.next.as_ref()
    }

    /// What the cloth is to know, where the Type tool works: asked
    /// once the panels have been drawn.
    pub fn on_cloth(&self) -> OnCloth {
        OnCloth {
            next: self.next.clone(),
            picking_path: self.picking_path,
            typing: self.keyed && self.picked.is_some(),
        }
    }

    /// Told before the panels are drawn: the tool in hand, and the
    /// thread new words are sewn in. A tool that types taken in hand
    /// (Type, or Type on a Path) shows the panel, where it was closed;
    /// put down, there's no more waiting for a path.
    pub fn attend(&mut self, tool: Tool, thread: Color, settings: &mut Settings) {
        if tool.types() && self.tool.is_some_and(|was| !was.types()) {
            settings.closes_panel(panels::Panel::Lettering.name(), false);
        }
        if tool.types() && self.next.is_none() {
            // (The words typed onto the cloth are set as the next are.)
            self.next = Next::usual();
        }
        if !tool.types() && !self.type_asked {
            self.picking_path = false;
        }
        self.tool = Some(tool);
        self.thread = thread;
        // (Until the panel is drawn, and says it has them.)
        self.keyed = false;
    }

    /// Told before anything is drawn: a press anywhere but in the field
    /// of words makes what was typed there one change, before whatever
    /// the press does.
    pub fn settle_words(&mut self, ctx: &egui::Context, document: &mut Document) {
        if !self.wording {
            return;
        }
        let field = self.field;
        let away = ctx.input(|input| {
            input.pointer.any_pressed() && input.pointer.interact_pos().is_none_or(|at| !field.contains(at))
        });
        if away {
            document.settle();
            self.wording = false;
        }
    }

    /// The lettering in hand no longer waits for a path: something was
    /// clicked for it, or it was given up.
    pub fn path_picked(&mut self) {
        self.picking_path = false;
    }

    /// Whether the lettering in hand waits for the path it's to go on.
    pub fn picking_path(&self) -> bool {
        self.picking_path
    }

    /// What was asked for here that's the app's to do, if anything was.
    pub fn asked(&mut self) -> Option<Asked> {
        self.asked.take()
    }

    /// Whether the lettering in hand was told to wait for its path
    /// since this was last asked: it's the Type tool that clicks it.
    pub fn takes_type(&mut self) -> bool {
        std::mem::take(&mut self.type_asked)
    }

    /// The families the list of fonts shows in the font itself, as it
    /// was last drawn: none, while it's shut.
    pub fn fonts_in_their_own(&self) -> Vec<String> {
        self.fonts.in_their_own()
    }

    /// The lettering as the fonts' window has it set, while it's open.
    pub fn fonts_browsed(&self) -> Option<&Lettering> {
        self.browser.as_ref().map(FontBrowser::set)
    }

    /// The fonts the fonts' window finds missing letters of the words
    /// tried there, by family in the order of their names, each with
    /// the letters it's missing. None, with the window shut, or until
    /// that's found for the words as they are.
    pub fn fonts_lacking(&mut self) -> Option<Vec<(String, Vec<String>)>> {
        self.browser.as_mut().and_then(FontBrowser::lacking)
    }

    /// The words the fonts' window pictures, as it last did: how many
    /// points of the screen there are to the millimetre in its picture,
    /// and the box round the words, mm. None, with the window shut or
    /// nothing of the words to show.
    pub fn fonts_previewed(&self) -> Option<(f64, broidy_engine::geom::Rect)> {
        self.browser.as_ref().and_then(FontBrowser::pictured)
    }

    /// The fonts' window, until it's answered: applied, the lettering
    /// in hand is set as it was set there, one change; cancelled, it's
    /// as it was.
    pub fn browse(&mut self, ctx: &egui::Context, document: &mut Document, unit: Unit) {
        let Some(browser) = &mut self.browser else {
            return;
        };
        let thread = document.thread_picked().unwrap_or(self.thread);
        let hoop = (document.design.hoop.width, document.design.hoop.height);
        let answer = browser.show(ctx, hoop, document.design.view.cloth, thread, unit);
        let Some(answer) = answer else {
            return;
        };
        self.browser = None;
        let (Answer::Apply(set), Some(next)) = (answer, self.next.as_mut()) else {
            return;
        };
        match document.lettering_picked().map(|object| object.id) {
            Some(id) => {
                document.settle();
                document.change_picked(|object| {
                    set_as(object, &set);
                });
                if let Some(object) = document.design.object(id) {
                    next.follow(object);
                    if let Some(kind) = kind_of(object) {
                        next.kind = kind;
                    }
                }
            }
            None => next.set_as(&set),
        }
    }

    /// The panel under its head, in the room it's given: the lettering
    /// in hand and how it's set; and its foot, with its font and its
    /// height in a line.
    pub fn show(&mut self, ui: &mut Ui, document: &mut Document, settings: &mut Settings) {
        if self.next.is_none() {
            self.next = Next::usual();
        }
        let Some(mut next) = self.next.take() else {
            // (No font at all to set words in: nothing to show.)
            panels::foot(ui, String::new());
            return;
        };
        let picked = document.lettering_picked().map(|object| object.id);
        self.picked = picked;
        if picked.is_none() {
            self.picking_path = false;
        }
        let shown = shown_of(document, picked, &next);
        let said = words();
        let summary = format!("{} · {}", shown.font, said.setting(height(&shown), 1, settings.unit));
        let room = panels::foot(ui, summary);
        let mut list = panels::list(ui, room);
        let mut hand = Hand {
            document,
            next: &mut next,
            picked,
            unit: settings.unit,
            tried: false,
            wording: self.wording,
        };
        egui::ScrollArea::vertical().auto_shrink(false).show(&mut list, |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(SIDE, 12))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    ui.set_width(ui.available_width());
                    self.rows(ui, &mut hand, &shown, settings);
                });
        });
        self.trying |= hand.tried;
        self.wording = hand.wording;
        // A slider let go of: however far it was dragged, it was one
        // change. And the field left: however much was typed.
        if self.trying && !ui.input(|input| input.pointer.any_down()) {
            hand.document.settle();
            self.trying = false;
        }
        if self.wording && !self.keyed {
            hand.document.settle();
            self.wording = false;
        }
        self.next = Some(next);
    }

    /// The rows, top to bottom.
    fn rows(&mut self, ui: &mut Ui, hand: &mut Hand<'_>, shown: &Lettering, settings: &mut Settings) {
        let said = words();
        self.words_row(ui, hand, shown);
        self.font_row(ui, hand, shown);
        self.style_row(ui, hand, shown, settings);
        if let Some(tall) = hand.length(ui, said.capital_height, (height(shown), TALL), 3.0..=40.0, 0.5) {
            hand.adjust(|lettering| set_height(lettering, tall));
        }
        let rail = closest(shown)..=furthest(shown);
        if let Some(room) = hand.length(ui, said.tracking, (shown.letter_spacing, TRACKING), rail, 0.1) {
            hand.adjust(|lettering| lettering.letter_spacing = room);
        }
        self.kerning(ui, hand, shown);
        if shown.text.contains('\n') {
            let apart = leading(shown);
            let figure = format!("{} ×", fixed(apart, 2));
            if let Some(apart) = slider_row(ui, said.leading, apart, LEADING, 0.5..=5.0, 0.05, &figure) {
                hand.adjust(|lettering| set_leading(lettering, apart));
            }
        }
        // Stretched (by the handles of its frame, say): how much, and
        // a way back to the font's own shape.
        let on_path = matches!(shown.baseline, Baseline::Along { .. });
        let (wide, tall) = (shown.stretch.0 * 100.0, shown.stretch.1 * 100.0);
        if !on_path && (wide.round() != 100.0 || tall.round() != 100.0) {
            if let Some(wide) = slider_row(
                ui,
                said.width,
                wide,
                Lettering::new("", "", 1.0).stretch.0 * 100.0,
                50.0..=200.0,
                1.0,
                &percent(wide),
            ) {
                hand.adjust(|lettering| lettering.stretch.0 = wide.round() / 100.0);
            }
            let room = titled(ui, "");
            let mut inside = beside(ui, said.reset_width, room, true);
            if widgets::capsule(&mut inside, said.reset_width, false, true).clicked() {
                hand.change(|lettering| lettering.stretch = (1.0, 1.0));
            }
        }
        self.align_row(ui, hand, shown);
        self.baseline(ui, hand, shown);
        self.stitch_row(ui, hand);
        if hand.picked.is_none() {
            ui.add_space(10.0);
            rule(ui);
            ui.add_space(10.0);
            let blank = hand.next.set.text.trim().is_empty();
            if widgets::capsule(ui, said.add_to_design, true, !blank).clicked()
                && let Some(object) = hand.next.at(Point::ZERO, self.thread)
            {
                let id = hand.document.add(object);
                hand.document.select(&[id]);
            }
            ui.add_space(6.0);
            note(ui, said.or_click_the_cloth);
        }
    }

    /// The words: a field of as many lines as they are, up to four.
    /// Each key sews them again; with none, the lettering picked stays
    /// as it was until there are some.
    fn words_row(&mut self, ui: &mut Ui, hand: &mut Hand<'_>, shown: &Lettering) {
        let colors = theme::palette(ui.ctx());
        let said = words();
        let font = theme::regular(13.0);
        let line = ui.fonts_mut(|fonts| fonts.row_height(&font));
        let tall = self.field_tall.clamp(line, 4.0 * line);
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), tall + 16.0), Sense::hover());
        let name = pos2(row.left(), row.top() + 3.0 + (line + 10.0) / 2.0);
        widgets::words_at(
            ui,
            name,
            Align2::LEFT_CENTER,
            said.text,
            theme::regular(12.5),
            colors.text_secondary,
        );
        let field = Rect::from_min_max(pos2(row.left() + TITLE, row.top() + 3.0), row.max - vec2(0.0, 3.0));
        self.field = field;

        // What the field has: the words in hand, unless they're being
        // typed here and are its own.
        let stale = (self.typed.as_ref()).is_none_or(|typed| typed.of != hand.picked || typed.said != shown.text);
        if stale {
            self.typed = Some(Typed {
                of: hand.picked,
                text: shown.text.clone(),
                said: shown.text.clone(),
            });
        }
        let Some(typed) = &mut self.typed else {
            return;
        };
        let id = egui::Id::unique("lettering-words");
        let keyed = ui.memory(|memory| memory.has_focus(id));
        let corners = CornerRadius::same(7);
        ui.painter().rect_filled(field, corners, colors.field);
        let edge = if keyed {
            Stroke::new(1.5, colors.accent)
        } else {
            Stroke::new(1.0, colors.divider)
        };
        ui.painter().rect_stroke(field, corners, edge, StrokeKind::Inside);
        let within = egui::UiBuilder::new().max_rect(field.shrink2(vec2(8.0, 5.0)));
        let mut inside = ui.new_child(within);
        let output = egui::ScrollArea::vertical()
            .id_salt("lettering-words")
            .max_height(4.0 * line)
            .show(&mut inside, |ui| {
                egui::TextEdit::multiline(&mut typed.text)
                    .id(id)
                    .font(font)
                    .text_color(colors.text)
                    .hint_text(egui::RichText::new(said.your_text).color(colors.text_secondary))
                    .frame(egui::Frame::NONE)
                    .margin(egui::Margin::ZERO)
                    .desired_width(ui.available_width())
                    .desired_rows(1)
                    .show(ui)
            })
            .inner;
        let response = output.response.response.clone();
        response.widget_info(|| {
            // (Told by its name, as the field of words it is.)
            let mut told = WidgetInfo::text_edit(true, &typed.text, &typed.text, said.your_text);
            told.label = Some(said.text.to_string());
            told
        });
        let now = output.galley.rect.height().max(line);
        if (now - self.field_tall).abs() > 0.5 {
            self.field_tall = now;
            ui.ctx().request_repaint();
        }
        if response.changed() {
            let text = typed.text.clone();
            if hand.picked.is_some() {
                hand.document.adjust_picked(|object| {
                    // (The room given between two letters stays with
                    // the two, wherever among the words they now are.)
                    set_again(object, &|lettering| lettering.reword(&text));
                });
                hand.wording = true;
                hand.followed();
                // (Whether or not there was anything to sew of them.)
                typed.said = shown_of(hand.document, hand.picked, hand.next).text;
            } else {
                hand.next.set.text = text.clone();
                typed.said = text;
            }
        }
        self.keyed = response.has_focus() || response.lost_focus();
        if response.lost_focus() {
            // However much was typed, it was one change. (None typed:
            // the field has what the lettering says again.)
            if std::mem::take(&mut hand.wording) {
                hand.document.settle();
            }
            self.typed = None;
        }
    }

    /// The font: its family, in a box that opens the fonts there are;
    /// and at the row's right, a button that opens the fonts' window on
    /// the lettering in hand.
    fn font_row(&mut self, ui: &mut Ui, hand: &mut Hand<'_>, shown: &Lettering) {
        let said = words();
        let room = titled(ui, said.font);
        let mut inside = beside(ui, said.font, room, true);
        let browse = mark(
            &mut inside,
            said.browse_fonts,
            self.browser.is_some(),
            |painter, rect, ink| {
                let letters = theme::font(13.0, SEMIBOLD);
                painter.text(rect.center(), Align2::CENTER_CENTER, "Aa", letters, ink);
            },
        );
        if browse.on_hover_text(said.browse_fonts).clicked() {
            self.fonts.shut();
            self.browser = Some(FontBrowser::new(shown, ui.ctx()));
        }
        inside.add_space(6.0);
        let wide = room.width() - SMALL - 6.0;
        let button = widgets::choice_box(&mut inside, said.font, &shown.font, wide);
        // (Lettering opened without its font: said here, where words
        // typed and sizes set change nothing until it has another.)
        if hand.picked.is_some() && !document::fonts().has(&shown.font) {
            let colors = theme::palette(ui.ctx());
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(said.font_not_here)
                    .font(theme::regular(12.0))
                    .color(colors.warning),
            );
            ui.add_space(4.0);
        }
        let Some(family) = self.fonts.show(&button, &shown.font, room.right()) else {
            return;
        };
        if hand.picked.is_some() {
            hand.document.change_picked(|object| {
                set_font_of(object, &family);
            });
            hand.followed();
            let sewn = hand.picked.and_then(|id| hand.document.design.object(id));
            if let Some(kind) = sewn.and_then(kind_of) {
                hand.next.kind = kind;
            }
        } else {
            hand.next.set_font(&family);
        }
    }

    /// Bold and italic, each on or off; and the thread, which opens
    /// the threads there are.
    fn style_row(&mut self, ui: &mut Ui, hand: &mut Hand<'_>, shown: &Lettering, settings: &mut Settings) {
        let colors = theme::palette(ui.ctx());
        let said = words();
        let room = titled(ui, said.style);
        let mut inside = beside(ui, said.style, room, false);
        let bold = mark(&mut inside, said.bold, shown.bold, |painter, rect, ink| {
            painter.text(rect.center(), Align2::CENTER_CENTER, "B", theme::font(15.0, BOLD), ink);
        });
        if bold.clicked() {
            hand.change(|lettering| lettering.bold = !lettering.bold);
        }
        let italic = mark(&mut inside, said.italic, shown.italic, |painter, rect, ink| {
            // A serif I, leaning: its stem, and a serif at its head and
            // its foot.
            let pen = Stroke::new(1.6, ink);
            let (middle, lean, half) = (rect.center(), 2.0, 5.5);
            let (head, foot) = (middle + vec2(lean, -half), middle + vec2(-lean, half));
            painter.line_segment([head, foot], pen);
            for end in [head, foot] {
                painter.line_segment([end - vec2(3.0, 0.0), end + vec2(3.0, 0.0)], pen);
            }
        });
        if italic.clicked() {
            hand.change(|lettering| lettering.italic = !lettering.italic);
        }
        inside.add_space(4.0);
        // The thread of what's picked, or the one new words are sewn in.
        let thread = hand.document.thread_picked().unwrap_or(self.thread);
        let (dot, response) = inside.allocate_exact_size(Vec2::splat(SMALL), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, said.thread_color));
        let open = self.threads.is_open();
        if inside.is_rect_visible(dot) {
            let ground = if response.is_pointer_button_down_on() {
                colors.pressed_fill()
            } else if response.hovered() || response.has_focus() || open {
                colors.quiet_fill()
            } else {
                Color32::TRANSPARENT
            };
            inside.painter().rect_filled(dot, CornerRadius::same(7), ground);
            let fill = Color32::from_rgb(thread.r, thread.g, thread.b);
            inside.painter().circle_filled(dot.center(), 10.0, fill);
            let edge = Stroke::new(1.0, Color32::from_black_alpha(46));
            inside.painter().circle_stroke(dot.center(), 9.5, edge);
        }
        let in_use = (settings.recent_threads.iter())
            .find(|recent| recent.color == thread)
            .cloned()
            .unwrap_or_else(|| Thread::of(thread));
        match self.threads.show(&response, &in_use, settings) {
            Some(Chosen::Thread(thread)) => self.asked = Some(Asked::Thread(thread)),
            Some(Chosen::NewColor) => self.asked = Some(Asked::NewColor),
            Some(Chosen::AddTable) => self.asked = Some(Asked::ColorTable),
            Some(Chosen::ShowTables) => self.asked = Some(Asked::ColorTables),
            None => {}
        }
        if !self.threads.is_open() {
            response.on_hover_text(format!("{}: {}", said.thread_color, in_use.title()));
        }
    }

    /// The room between a pair of letters, more or less than the font
    /// gives them: how much, and which pair.
    fn kerning(&mut self, ui: &mut Ui, hand: &mut Hand<'_>, shown: &Lettering) {
        let colors = theme::palette(ui.ctx());
        let said = words();
        let letters: Vec<char> = shown.text.chars().collect();
        if letters.len() < 2 {
            return;
        }
        let at = self.pair.clamp(1, letters.len() - 1);
        if let Some(room) = hand.length(
            ui,
            said.kern,
            (shown.kern(at), Lettering::new("", "", 1.0).kern(at)),
            -3.0..=3.0,
            0.05,
        ) {
            hand.adjust(|lettering| lettering.set_kern(at, room));
        }
        let room = titled(ui, said.pair);
        let mut inside = beside(ui, said.pair, room, false);
        if widgets::icon_button(&mut inside, Icon::Back, said.previous_pair, 28.0).clicked() {
            self.pair = if at <= 1 { letters.len() - 1 } else { at - 1 };
        }
        let pair = format!("{} {}", letter_shown(letters[at - 1]), letter_shown(letters[at]));
        let (place, response) = inside.allocate_exact_size(vec2(48.0, 28.0), Sense::hover());
        let told = pair.clone();
        response.widget_info(move || WidgetInfo::labeled(Role::Label, true, &told));
        let font = theme::font(13.0, SEMIBOLD);
        widgets::words_at(&inside, place.center(), Align2::CENTER_CENTER, &pair, font, colors.text);
        if widgets::icon_button(&mut inside, Icon::Shut, said.next_pair, 28.0).clicked() {
            self.pair = if at >= letters.len() - 1 { 1 } else { at + 1 };
        }
    }

    /// Where the lines line up: at their left, their middle or their
    /// right. On a path, it's within the room they have on it.
    fn align_row(&mut self, ui: &mut Ui, hand: &mut Hand<'_>, shown: &Lettering) {
        let said = words();
        let room = titled(ui, said.align_lines);
        let mut inside = beside(ui, said.align_lines, room, false);
        let ways = [
            (Align::Start, said.align_left, Icon::AlignLeft),
            (Align::Middle, said.align_center, Icon::AlignCenter),
            (Align::End, said.align_right, Icon::AlignRight),
        ];
        let along = room_on(&mut hand.document.lettering_room, hand.picked, shown);
        for (align, name, icon) in ways {
            let pressed = mark(&mut inside, name, shown.align == align, |painter, rect, ink| {
                icons::paint(
                    painter,
                    icon,
                    Rect::from_center_size(rect.center(), Vec2::splat(16.0)),
                    ink,
                );
            });
            if pressed.on_hover_text(name).clicked() {
                hand.change(|lettering| {
                    lettering.align = align;
                    if let (Some((room, closed)), Baseline::Along { start, flip, .. }) =
                        (along, &mut lettering.baseline)
                    {
                        *start = along_start(room.start, room.end, align, closed, *flip);
                    }
                });
            }
        }
    }

    /// What the letters stand on: a straight line, an arc (over the top
    /// of it or under the bottom), or a path the lettering was put on.
    fn baseline(&mut self, ui: &mut Ui, hand: &mut Hand<'_>, shown: &Lettering) {
        let colors = theme::palette(ui.ctx());
        let said = words();
        if let Baseline::Along { flip, .. } = &shown.baseline {
            let flip = *flip;
            let Some((had, closed)) = room_on(&mut hand.document.lettering_room, hand.picked, shown) else {
                return;
            };
            let (from, to) = (had.start, had.end);
            let room = titled(ui, said.baseline);
            let on = widgets::fitted(
                ui,
                said.on_a_path,
                theme::font(12.5, MEDIUM),
                colors.text,
                room.width() - 96.0,
            );
            let at = pos2(room.left(), room.center().y - on.size().y / 2.0);
            let told = ui.interact(
                Rect::from_min_size(at, on.size()),
                ui.scope_id().with("on-a-path"),
                Sense::hover(),
            );
            told.widget_info(|| WidgetInfo::labeled(Role::Label, true, said.on_a_path));
            ui.painter().galley(at, on, colors.text);
            let mut inside = beside(ui, said.straighten, room, true);
            let straight = widgets::capsule(&mut inside, said.straighten, false, true);
            if straight.on_hover_text(said.straighten_hint).clicked() {
                self.picking_path = false;
                hand.document.change_picked(|object| {
                    straighten(object);
                });
                hand.followed();
                return;
            }
            let align = shown.align;
            let (start, end) = (from * 100.0, to.unwrap_or(1.0) * 100.0);
            let mut set = None;
            if let Some(start) = slider_row(
                ui,
                said.path_start,
                start,
                None::<f64>,
                0.0..=100.0,
                1.0,
                &percent(start),
            ) {
                set = Some(had.started(start.round() / 100.0, closed));
            }
            if let Some(end) = slider_row(ui, said.path_end, end, None::<f64>, 0.0..=100.0, 1.0, &percent(end)) {
                set = Some(had.ended(end.round() / 100.0, closed));
            }
            if let Some(room) = set {
                hand.document.lettering_room = Some(room);
                let onto = along_start(room.start, room.end, align, closed, flip);
                hand.adjust(|lettering| {
                    if let Baseline::Along { start, .. } = &mut lettering.baseline {
                        *start = onto;
                    }
                });
            }
            let turned = toggle_row(ui, said.path_side, said.flip, flip);
            if let Some(turned) = turned {
                // (Where it is along the path, from its other end.)
                let room = had.turned();
                hand.document.lettering_room = Some(room);
                let onto = along_start(room.start, room.end, align, closed, turned);
                hand.change(|lettering| {
                    if let Baseline::Along { start, flip, .. } = &mut lettering.baseline {
                        (*start, *flip) = (onto, turned);
                    }
                });
            }
            return;
        }
        let radius = match shown.baseline {
            Baseline::Arc { radius } => radius,
            _ => 0.0,
        };
        let way = if radius > 0.0 {
            1
        } else if radius < 0.0 {
            2
        } else {
            0
        };
        let ways = [said.straight, said.arc_over, said.arc_under];
        if let Some(way) = pick(ui, "lettering-baseline", said.baseline, &ways, way) {
            let round = if radius == 0.0 { ARC } else { radius.abs() };
            let baseline = match way {
                1 => Baseline::Arc { radius: round },
                2 => Baseline::Arc { radius: -round },
                _ => Baseline::Level,
            };
            hand.change(|lettering| lettering.baseline = baseline.clone());
        }
        if radius != 0.0
            && let Some(round) = hand.radius(ui, said.arc_radius, radius.abs(), ARC)
        {
            let radius = radius.signum() * round;
            hand.adjust(|lettering| lettering.baseline = Baseline::Arc { radius });
        }
        // On a path: the lettering picked, and the next thing clicked.
        if hand.picked.is_some() {
            let room = titled(ui, "");
            let mut inside = beside(ui, said.put_on_a_path, room, false);
            if widgets::capsule(&mut inside, said.put_on_a_path, self.picking_path, true).clicked() {
                self.picking_path = !self.picking_path;
                self.type_asked = self.picking_path;
            }
            if self.picking_path {
                note(ui, said.click_the_path);
                ui.add_space(6.0);
            }
        }
    }

    /// The stitch the letters are sewn in: satin, fill or run.
    fn stitch_row(&mut self, ui: &mut Ui, hand: &mut Hand<'_>) {
        let said = words();
        let sewn = match hand.picked {
            Some(id) => hand.document.design.object(id).and_then(kind_of),
            None => Some(hand.next.kind),
        };
        let now = sewn.and_then(|kind| Kind::ALL.iter().position(|each| *each == kind));
        let names = [said.kind_name("satin"), said.kind_name("fill"), said.kind_name("run")];
        let Some(chosen) = pick(
            ui,
            "lettering-stitch",
            said.satin_style,
            &names,
            now.unwrap_or(usize::MAX),
        ) else {
            return;
        };
        let kind = Kind::ALL[chosen];
        hand.next.sew_as(kind);
        if hand.picked.is_some() {
            hand.document.change_picked(|object| sew_as(object, kind));
        }
    }
}

/// A setting that's one of a few, as the Stitch panel has them (see
/// [`crate::stitch::pick_row`]): `name` tells its rail from any other
/// in the window, whatever the two are called.
fn pick(ui: &mut Ui, name: &str, title: &str, choices: &[&str], chosen: usize) -> Option<usize> {
    let colors = theme::palette(ui.ctx());
    let font = theme::font(12.0, SEMIBOLD);
    let widest = (choices.iter())
        .map(|choice| {
            let words = (ui.painter()).layout_no_wrap(choice.to_string(), font.clone(), colors.text);
            words.size().x
        })
        .fold(0.0, f32::max);
    let mut now = chosen;
    let needed = (widest + 14.0) * choices.len() as f32 + 4.0;
    let changed = if needed <= ui.available_width() - TITLE {
        let room = titled(ui, title);
        let mut inside = beside(ui, name, room, true);
        let wide = room.width();
        widgets::segmented(&mut inside, name, choices, &mut now, wide)
    } else {
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
        let named = theme::regular(12.5);
        widgets::words_at(
            ui,
            line.left_center(),
            Align2::LEFT_CENTER,
            title,
            named,
            colors.text_secondary,
        );
        let wide = ui.available_width();
        let changed = widgets::segmented(ui, name, choices, &mut now, wide);
        ui.add_space(6.0);
        changed
    };
    changed.then_some(now)
}

/// The lettering in hand as it's shown: the one picked, with what its
/// placement has made of its size its own; or the next.
fn shown_of(document: &Document, picked: Option<ObjectId>, next: &Next) -> Lettering {
    let of = picked
        .and_then(|id| document.design.object(id))
        .and_then(|object| object.lettering.clone());
    match of {
        Some(mut lettering) => {
            lettering.take_size();
            lettering
        }
        None => next.set.clone(),
    }
}

/// A letter of a pair, as it's shown: what can't be seen has a sign.
fn letter_shown(letter: char) -> String {
    match letter {
        '\n' => "⏎".to_string(),
        ' ' => "␣".to_string(),
        letter => letter.to_string(),
    }
}

/// A number to so many places, all of them, as the language writes it.
pub(crate) fn fixed(number: f64, places: usize) -> String {
    let text = format!("{number:.places$}");
    // (Whichever mark the language sets before a number's parts.)
    if words().figure(0.5, 1).contains(',') {
        text.replace('.', ",")
    } else {
        text
    }
}

/// A button that's on or off, with a small picture of what it turns:
/// on the accent's wash, its picture in the accent, while it's on.
pub(crate) fn mark(ui: &mut Ui, name: &str, on: bool, picture: impl FnOnce(&Painter, Rect, Color32)) -> Response {
    let colors = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(SMALL), Sense::click());
    let said = name.to_string();
    response.widget_info(move || WidgetInfo::selected(Role::Button, true, on, &said));
    if ui.is_rect_visible(rect) {
        let corners = CornerRadius::same(7);
        let fill = if on {
            colors.accent_wash()
        } else if response.is_pointer_button_down_on() || response.hovered() {
            colors.pressed_fill()
        } else {
            colors.quiet_fill()
        };
        ui.painter().rect_filled(rect, corners, fill);
        if response.has_focus() {
            let ring = Stroke::new(2.0, colors.accent);
            ui.painter().rect_stroke(rect, corners, ring, StrokeKind::Outside);
        }
        let ink = if on { colors.accent } else { colors.icon() };
        picture(ui.painter(), rect, ink);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use broidy_engine::geom::pt;

    #[test]
    fn an_arcs_radius_is_read_along_its_rail_by_how_many_times_and_stepped_by_tidy_figures() {
        // From end to end, and each quarter of the rail five times the
        // radius of the one before.
        assert_eq!((radius_at(0.0), radius_at(1.0)), (8.0, 5000.0));
        assert_eq!(
            (radius_at(0.25), radius_at(0.5), radius_at(0.75)),
            (40.0, 200.0, 1000.0)
        );
        for mm in [8.0, 20.0, 80.0, 455.0, 5000.0] {
            assert_eq!(radius_at(radius_share(mm)), mm, "{mm}");
        }
        assert!(radius_share(8.0).abs() < 1e-12 && (radius_share(5000.0) - 1.0).abs() < 1e-12);
        // Whatever the rail says is a figure it's set by.
        for along in 0..=260 {
            let mm = radius_at(f64::from(along) / 260.0);
            let step = radius_step(mm);
            assert!(((mm / step).round() * step - mm).abs() < 1e-9, "{mm}");
        }

        // A step is half a mm under 100, 5 to a metre, 50 beyond: up
        // and down across where it changes, and from a figure that
        // isn't one of them to the next that is.
        assert_eq!((radius_stepped(20.0, 1.0), radius_stepped(20.0, -1.0)), (20.5, 19.5));
        assert_eq!((radius_stepped(99.5, 1.0), radius_stepped(100.0, 1.0)), (100.0, 105.0));
        assert_eq!(
            (radius_stepped(100.0, -1.0), radius_stepped(105.0, -1.0)),
            (99.5, 100.0)
        );
        assert_eq!(
            (radius_stepped(995.0, 1.0), radius_stepped(1000.0, 1.0)),
            (1000.0, 1050.0)
        );
        assert_eq!(
            (radius_stepped(1000.0, -1.0), radius_stepped(1050.0, -1.0)),
            (995.0, 1000.0)
        );
        assert_eq!((radius_stepped(45.3, 1.0), radius_stepped(45.3, -1.0)), (45.5, 45.0));
        assert_eq!(radius_stepped(20.0, 3.0), 21.5);
        // No further than the ends; nor back to them at a step from one
        // that's past them (words made larger with their arc).
        assert_eq!((radius_stepped(8.0, -1.0), radius_stepped(5000.0, 1.0)), (8.0, 5000.0));
        assert_eq!(
            (radius_stepped(6020.0, 1.0), radius_stepped(6020.0, -1.0)),
            (6020.0, 6000.0)
        );
        assert_eq!((radius_stepped(5.2, -1.0), radius_stepped(5.2, 1.0)), (5.2, 5.5));
    }

    #[test]
    fn the_systems_own_fonts_whose_names_begin_with_a_dot_arent_listed() {
        // (The Mac keeps the pieces of its own font so: one of numbers
        // alone, one for each other script. No other program lists them.)
        let families = [
            "Bebas Neue",
            ".SF Arabic",
            "arial",
            ".Keyboard",
            "Zapfino",
            "Bebas Neue",
        ];
        let listed = listed(families.map(String::from).to_vec(), &["Zapfino".to_string()]);
        let named: Vec<(&str, bool)> = listed.iter().map(|font| (font.family.as_str(), font.lines)).collect();
        assert_eq!(named, [("arial", false), ("Bebas Neue", false), ("Zapfino", true)]);
        assert!(fonts().iter().all(|font| !font.family.starts_with('.')));
    }

    const NAVY: Color = Color::rgb(0x1D, 0x2F, 0x5F);

    /// Words in one of Broidy's own fonts, set as the next are to begin
    /// with.
    fn next_in(family: &str) -> Next {
        let mut next = Next::usual().unwrap();
        next.set_font(family);
        next
    }

    #[test]
    fn the_fonts_made_for_embroidery_are_the_ones_the_list_says() {
        // (The list that goes with the fonts: `fonts/fonts.json`.)
        let listed: serde_json::Value = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../fonts/fonts.json"
        )))
        .unwrap();
        let listed = listed["fonts"].as_array().unwrap();
        assert_eq!(listed.len(), 17);
        for font in listed {
            let family = font["family"].as_str().unwrap();
            let lines = font["singleLine"].as_bool().unwrap_or(false);
            assert_eq!(is_line_font(family), lines, "{family}");
            assert!(fonts().iter().any(|font| font.family == family && font.lines == lines));
        }
        assert_eq!(document::line_fonts().len(), 6);
        // In the order of their names, whatever the case of their letters.
        let families: Vec<String> = fonts().iter().map(|font| font.family.to_lowercase()).collect();
        assert!(families.windows(2).all(|two| two[0] < two[1]));
        // Found by some of a name, all of them or those of a kind.
        let names = |kinds, search: &str| -> Vec<&str> {
            (found(fonts(), kinds, search).iter())
                .map(|font| font.family.as_str())
                .collect()
        };
        assert_eq!(
            names(FontKinds::All, " ems "),
            ["EMS Allure", "EMS Readability", "EMS Tech"]
        );
        assert_eq!(names(FontKinds::Satin, "ems"), [""; 0]);
        assert_eq!(names(FontKinds::Run, "hershey"), ["Hershey Sans", "Hershey Script"]);
        assert!(names(FontKinds::Run, "").len() == 6 && !names(FontKinds::Satin, "oswald").is_empty());
    }

    #[test]
    fn words_are_set_by_the_height_of_their_capitals() {
        let next = Next::usual().unwrap();
        assert_eq!(Some(next.set.font.as_str()), usual_font());
        assert_eq!((height(&next.set), leading(&next.set)), (8.0, 1.5));
        assert_eq!(
            (next.set.letter_spacing, next.set.bold, next.set.italic),
            (0.4, true, false)
        );
        assert_eq!(
            (next.set.align, next.kind, next.set.text.as_str()),
            (Align::Middle, Kind::Satin, "Text")
        );
        // Their capitals are that tall, sewn; and in another font too.
        for family in ["Oswald", "Graduate", "Bebas Neue"] {
            let mut set = next.set.clone();
            set_font(&mut set, family);
            assert_eq!((height(&set), leading(&set)), (8.0, 1.5), "{family}");
            set.text = "H".into();
            set.bold = false;
            let round = text::outline(&set, document::fonts()).unwrap().tight_bounds();
            assert!((round.height() - 8.0).abs() < 0.01, "{family}: {round:?}");
        }
        // Put on the cloth, the middle of their letters is where it's said.
        let words = next.at(pt(10.0, -5.0), NAVY).unwrap();
        assert!(words.path.tight_bounds().center().distance(pt(10.0, -5.0)) < 1e-6);
        assert!(matches!(&words.stitch, Stitch::Satin(_)));
        assert_eq!(words.name, "Text");
        let mut none = next.clone();
        none.set.text = " \n ".into();
        assert!(none.at(pt(0.0, 0.0), NAVY).is_none());
    }

    #[test]
    fn a_layer_is_called_by_its_first_line_cut_short() {
        assert_eq!(name_of("  Bom dia \nmundo"), "Bom dia");
        assert_eq!(name_of("abcdefghijklmnopqrstuvwxyz"), "abcdefghijklmnopqrstuvwx…");
        assert_eq!(name_of("abcdefghijklmnopqrstuvwx"), "abcdefghijklmnopqrstuvwx");
        assert_eq!(name_of("  "), "Text");
    }

    #[test]
    fn a_font_made_for_embroidery_is_sewn_along_its_lines() {
        // The next words: a satin or a fill is a run in such a font, and
        // that run a satin again in a font of outlines; a run chosen for
        // a font of outlines stays, in another.
        let mut next = next_in("Oswald");
        next.set_font("EMS Tech");
        assert_eq!(next.kind, Kind::Run);
        next.sew_as(Kind::Fill);
        assert_eq!(next.kind, Kind::Run);
        next.set_font("Graduate");
        assert_eq!(next.kind, Kind::Satin);
        next.sew_as(Kind::Run);
        next.set_font("Oswald");
        assert_eq!(next.kind, Kind::Run);

        // Lettering there is, the same; and its capitals stay as tall.
        let mut words = next_in("Oswald").at(pt(0.0, 0.0), NAVY).unwrap();
        assert!(set_font_of(&mut words, "Hershey Sans"));
        assert!(
            matches!(&words.stitch, Stitch::Run(run) if run.joined),
            "{:?}",
            words.stitch
        );
        assert_eq!(height(words.lettering.as_ref().unwrap()), 8.0);
        // A satin along its lines is as thin as a satin is sewn; what
        // would fill them is still a run.
        sew_as(&mut words, Kind::Satin);
        assert!(matches!(&words.stitch, Stitch::Satin(satin) if satin.width == 1.0));
        sew_as(&mut words, Kind::Fill);
        assert_eq!(kind_of(&words), Some(Kind::Run));
        assert!(set_font_of(&mut words, "Graduate"));
        assert_eq!(kind_of(&words), Some(Kind::Satin));
        // In the same font again, nothing changes.
        assert!(!set_font_of(&mut words, "Graduate"));
        // A satin along a font's lines stays that satin as the words
        // are set again; in a font of outlines it's a satin across
        // their strokes, and a running stitch chosen for outlines runs
        // letter by letter along lines.
        assert!(set_font_of(&mut words, "EMS Tech"));
        sew_as(&mut words, Kind::Satin);
        assert!(set_again(&mut words, &|lettering| lettering.text = "Oi".into()));
        assert!(
            matches!(&words.stitch, Stitch::Satin(satin) if satin.width == 1.0),
            "{:?}",
            words.stitch
        );
        assert!(set_font_of(&mut words, "Graduate"));
        // (Divided at its strokes' corners, as letters are.)
        assert_eq!(
            words.stitch,
            Stitch::Satin(SatinStitch {
                corners: SatinCorners::Divided,
                ..SatinStitch::auto()
            })
        );
        sew_as(&mut words, Kind::Run);
        assert!(set_font_of(&mut words, "Hershey Script"));
        assert!(matches!(&words.stitch, Stitch::Run(run) if run.joined));
        assert!(set_font_of(&mut words, "Graduate"));
        assert_eq!(kind_of(&words), Some(Kind::Satin));
        // In a font of outlines: across each stroke, filled, or along
        // the outlines; one sewn so already stays as it's set.
        sew_as(&mut words, Kind::Fill);
        assert!(matches!(&words.stitch, Stitch::Fill(_)));
        sew_as(&mut words, Kind::Run);
        assert!(matches!(&words.stitch, Stitch::Run(run) if !run.joined));
        if let Stitch::Run(run) = &mut words.stitch {
            run.passes = 3;
        }
        sew_as(&mut words, Kind::Run);
        assert!(matches!(&words.stitch, Stitch::Run(run) if run.passes == 3));
    }

    #[test]
    fn lettering_is_set_again_where_it_is_and_called_by_its_words() {
        let mut words = next_in("Graduate").at(pt(10.0, 5.0), NAVY).unwrap();
        let round = words.path.tight_bounds();
        // Resized by its frame, what's set is what it's seen to be.
        words.transform(Transform::scale(2.0, 2.0).about(round.center()));
        assert_eq!(height(words.lettering.as_ref().unwrap()), 8.0);
        assert!(set_again(&mut words, &|lettering| lettering.italic = true));
        let set = words.lettering.as_ref().unwrap();
        assert_eq!((height(set), set.letter_spacing), (16.0, 0.8));
        let now = words.path.tight_bounds();
        assert!((now.height() - 2.0 * round.height()).abs() < 0.5, "{now:?}");
        let moved = now.center() - round.center();
        assert!(moved.x.abs() < 4.0 && moved.y.abs() < 1.0, "{moved:?}");
        // Its words changed, it's called by them; with none, or with
        // nothing any different, it stays as it is.
        assert!(set_again(&mut words, &|lettering| lettering.text = "Bom dia\nmundo".into()));
        assert_eq!(words.name, "Bom dia");
        let before = words.clone();
        assert!(!set_again(&mut words, &|lettering| lettering.text = " ".into()));
        assert!(!set_again(&mut words, &|lettering| lettering.italic = true));
        assert_eq!(words, before);

        // The next words follow it: all but what they say, where they
        // are and the room before single letters.
        let mut next = Next::usual().unwrap();
        assert!(set_again(&mut words, &|lettering| lettering.set_kern(2, 0.5)));
        next.follow(&words);
        assert_eq!(next.set.text, "Text");
        assert_eq!(
            (height(&next.set), next.set.italic, next.set.font.as_str()),
            (16.0, true, "Graduate")
        );
        assert!(next.set.kerning.is_empty() && next.set.placement == Transform::IDENTITY);
    }

    #[test]
    fn lettering_goes_on_a_path_and_comes_off_it() {
        let mut words = next_in("Graduate").at(pt(0.0, 0.0), NAVY).unwrap();
        let line = Path::line(pt(-30.0, 20.0), pt(30.0, 20.0));
        assert!(put_along(&mut words, &line));
        let set = words.lettering.as_ref().unwrap();
        assert!(matches!(&set.baseline, Baseline::Along { start, end: None, flip: false, .. } if *start == 0.0));
        // Along an open line it starts where the line does, standing on it.
        assert_eq!(set.align, Align::Start);
        let round = words.path.tight_bounds();
        assert!(
            (round.min.x + 30.0).abs() < 1.5 && (round.max.y - 20.0).abs() < 0.5,
            "{round:?}"
        );
        // Straightened, it's level where it was; and what's straight
        // already stays.
        assert!(straighten(&mut words));
        assert_eq!(words.lettering.as_ref().unwrap().baseline, Baseline::Level);
        assert!(words.path.tight_bounds().center().distance(round.center()) < 1e-6);
        assert!(!straighten(&mut words));
        // What has no length is no path to go on.
        let before = words.clone();
        assert!(!put_along(&mut words, &Path::new()));
        assert_eq!(words, before);
    }

    #[test]
    fn the_room_on_a_path_is_where_the_lettering_is_aligned_in() {
        // From the room's start, its middle or its end.
        assert_eq!(along_start(0.2, Some(0.8), Align::Start, false, false), 0.2);
        assert_eq!(along_start(0.2, Some(0.8), Align::Middle, false, false), 0.5);
        assert_eq!(along_start(0.2, Some(0.8), Align::End, false, false), 0.8);
        // With no end, or one that isn't past the start, from the start.
        assert_eq!(along_start(0.3, None, Align::End, false, false), 0.3);
        assert_eq!(along_start(0.6, Some(0.4), Align::Middle, false, false), 0.6);
        // Round a closed path the room goes on past where it closes.
        assert!((along_start(0.8, Some(0.2), Align::Middle, true, false) - 0.0).abs() < 1e-9);
        // On the other side, the same place is as far from the other end.
        assert!((along_start(0.2, Some(0.8), Align::Start, false, true) - 0.8).abs() < 1e-9);
        // Where nothing more is known of it, the room is from where
        // it's set, and that's where it's set again.
        for (start, flip) in [(0.0, false), (0.35, false), (0.35, true), (1.0, true)] {
            let (from, to) = room_of(start, flip);
            for align in [Align::Start, Align::Middle, Align::End] {
                assert!((along_start(from, to, align, false, flip) - start).abs() < 1e-9);
            }
        }
    }
}
