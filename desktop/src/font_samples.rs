//! The fonts' names, each set in the font it's the name of: what the
//! list of fonts shows in place of the name in the app's own letters.
//!
//! A name is set by the engine as words on the cloth are, and drawn
//! once as a picture of how much of each point of the screen its
//! letters cover, for the list to paint in the color of its words. A
//! font drawn in single lines has them drawn with a pen. A font that
//! hasn't the letters of its own name (one of symbols, say) has none:
//! its row says it in the app's letters, as before.
//!
//! Setting a name takes a moment, and there are hundreds: it's done off
//! to one side, the names asked for last (the ones in sight) first, and
//! each is kept for as long as the app runs.

use crate::document;
use broidy_engine::geom::{Path, Segment};
use broidy_engine::model::Lettering;
use broidy_engine::text::{self, Fonts};
use eframe::egui;
use resvg::tiny_skia;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};

/// How tall a name's capitals are, pt: the fonts are each set at the
/// size that makes them so, as words on the cloth are, for a font of
/// small letters to be read as well as one of large. And the sizes
/// that's kept between, pt, whatever its capitals.
const CAPITALS: f64 = 11.5;
const SIZES: (f64, f64) = (13.0, 24.0);
/// How far down its row a name stands: where its letters' feet are, as
/// a share of the row's height.
const STANDS: f32 = 0.68;
/// How wide the pen is that draws a font of single lines, pt.
const PEN: f32 = 1.1;
/// A name is drawn no wider than this, pt: one that would be is set
/// that much smaller.
const WIDEST: f32 = 420.0;
/// The room left clear at each end of a name, in points of the screen.
pub const ROOM: usize = 1;
/// The size the engine sets a name in, to be made the size it's shown.
const SET: f64 = 100.0;

/// A name in its own font: how much of each point of the screen its
/// letters cover (0 to 255), row after row from the top, `size` across
/// and down.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sample {
    pub size: [usize; 2],
    pub cover: Vec<u8>,
}

/// What's known of a family's name in its own font.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Known {
    /// It's still to be set.
    NotYet,
    /// The font hasn't the letters of its name, or isn't there.
    Cant,
    Set(Arc<Sample>),
}

/// `words` set in a family, for a row `tall` pt high on a screen with
/// `sharp` points to the pt: none, where the family isn't among
/// `fonts`, or hasn't a letter for each of the words'.
pub fn set(words: &str, family: &str, lines: bool, tall: f32, sharp: f32, fonts: &Fonts) -> Option<Sample> {
    let lettering = Lettering::new(words, family, SET);
    if !text::stand_ins(&lettering, fonts).ok()?.is_empty() {
        return None;
    }
    let outline = text::outline(&lettering, fonts).ok()?;
    let round = outline.tight_bounds();
    if !(round.width() > 0.0 && round.width().is_finite()) {
        return None;
    }
    let pen = PEN * sharp;
    let widest = f64::from(WIDEST * sharp);
    let size = (CAPITALS / text::capitals(family, fonts)).clamp(SIZES.0, SIZES.1);
    let scale = (size * f64::from(sharp) / SET).min(widest / round.width());
    let wide = (round.width() * scale).ceil() as usize + 2 * ROOM + if lines { pen.ceil() as usize } else { 0 };
    let high = (tall * sharp).round().max(1.0) as usize;
    let left = ROOM as f64 + if lines { f64::from(pen) / 2.0 } else { 0.0 };
    let feet = f64::from((tall * sharp * STANDS).round());
    let at = |p: broidy_engine::geom::Point| (((p.x - round.min.x) * scale + left) as f32, (p.y * scale + feet) as f32);
    // (A name of nothing but spaces, or all of it out of its row.)
    painted(&outline, lines.then_some(pen), [wide, high], at)
        .filter(|sample| sample.cover.iter().any(|covered| *covered > 0))
}

/// An outline as a picture `size` across and down, each of its points
/// put where `at` says: filled in, or (with a `pen` so wide) drawn
/// along, as a font of single lines is.
pub fn painted(
    outline: &Path,
    pen: Option<f32>,
    size: [usize; 2],
    at: impl Fn(broidy_engine::geom::Point) -> (f32, f32),
) -> Option<Sample> {
    let drawn = drawn(outline, at)?;
    let mut picture = tiny_skia::Pixmap::new(u32::try_from(size[0]).ok()?, u32::try_from(size[1]).ok()?)?;
    let mut ink = tiny_skia::Paint::default();
    ink.set_color(tiny_skia::Color::WHITE);
    ink.anti_alias = true;
    let as_it_is = tiny_skia::Transform::identity();
    if let Some(width) = pen {
        let stroke = tiny_skia::Stroke {
            width,
            line_cap: tiny_skia::LineCap::Round,
            line_join: tiny_skia::LineJoin::Round,
            ..Default::default()
        };
        picture.stroke_path(&drawn, &ink, &stroke, as_it_is, None);
    } else {
        picture.fill_path(&drawn, &ink, tiny_skia::FillRule::Winding, as_it_is, None);
    }
    let cover: Vec<u8> = picture.pixels().iter().map(|point| point.alpha()).collect();
    Some(Sample { size, cover })
}

/// An outline as the picture's pen draws it, each of its points put
/// where `at` says.
fn drawn(outline: &Path, at: impl Fn(broidy_engine::geom::Point) -> (f32, f32)) -> Option<tiny_skia::Path> {
    let mut pen = tiny_skia::PathBuilder::new();
    for stroke in &outline.subpaths {
        let (x, y) = at(stroke.start);
        pen.move_to(x, y);
        for segment in &stroke.segments {
            match *segment {
                Segment::Line(to) => {
                    let (x, y) = at(to);
                    pen.line_to(x, y);
                }
                Segment::Quad(by, to) => {
                    let ((bx, by), (x, y)) = (at(by), at(to));
                    pen.quad_to(bx, by, x, y);
                }
                Segment::Cubic(first, second, to) => {
                    let ((ax, ay), (bx, by), (x, y)) = (at(first), at(second), at(to));
                    pen.cubic_to(ax, ay, bx, by, x, y);
                }
            }
        }
        if stroke.closed {
            pen.close();
        }
    }
    pen.finish()
}

/// The names set and the ones waited for.
#[derive(Default)]
struct Shelf {
    /// What they're set for: a row so tall, on a screen so sharp. Asked
    /// for another, they're all set again.
    tall: f32,
    sharp: f32,
    /// The families still to set, the next first, each with whether
    /// it's drawn in single lines.
    wanted: VecDeque<(String, bool)>,
    made: HashMap<String, Option<Arc<Sample>>>,
    /// Whether they're being set, off to one side; and what to tell
    /// when one is, to be shown.
    setting: bool,
    ctx: Option<egui::Context>,
}

fn shelf() -> &'static (Mutex<Shelf>, Condvar) {
    static SHELF: OnceLock<(Mutex<Shelf>, Condvar)> = OnceLock::new();
    SHELF.get_or_init(Default::default)
}

/// The shelf, for a row so tall on the screen `ctx` draws on: emptied,
/// where it was for another.
fn held(ctx: &egui::Context, tall: f32) -> MutexGuard<'static, Shelf> {
    let mut shelf = shelf().0.lock().unwrap_or_else(|e| e.into_inner());
    let sharp = ctx.pixels_per_point();
    if shelf.tall != tall || shelf.sharp != sharp {
        (shelf.tall, shelf.sharp) = (tall, sharp);
        shelf.wanted.clear();
        shelf.made.clear();
    }
    shelf.ctx = Some(ctx.clone());
    if !shelf.setting {
        shelf.setting = std::thread::Builder::new()
            .name("font names".into())
            .spawn(set_them)
            .is_ok();
    }
    shelf
}

/// Asks for the names of these families, each with whether it's drawn
/// in single lines, in rows `tall` pt high: after any asked for
/// already. (The list of fonts asks for them all as it opens.)
pub fn ask<'a>(ctx: &egui::Context, families: impl Iterator<Item = (&'a str, bool)>, tall: f32) {
    let mut shelf = held(ctx, tall);
    for (family, lines) in families {
        if !shelf.made.contains_key(family) && !shelf.wanted.iter().any(|(wanted, _)| wanted == family) {
            shelf.wanted.push_back((family.to_string(), lines));
        }
    }
    drop(shelf);
    shelf_changed();
}

/// A family's name in its own font, for a row `tall` pt high: not yet
/// set, it's the next to be.
pub fn known(ctx: &egui::Context, family: &str, lines: bool, tall: f32) -> Known {
    let mut shelf = held(ctx, tall);
    match shelf.made.get(family) {
        Some(Some(sample)) => return Known::Set(sample.clone()),
        Some(None) => return Known::Cant,
        None => {}
    }
    if shelf.wanted.front().is_none_or(|(next, _)| next != family) {
        shelf.wanted.retain(|(wanted, _)| wanted != family);
        shelf.wanted.push_front((family.to_string(), lines));
    }
    drop(shelf);
    shelf_changed();
    Known::NotYet
}

fn shelf_changed() {
    shelf().1.notify_all();
}

/// Sets the names waited for, one after another, for as long as the
/// app runs.
fn set_them() {
    let (shelf, changed) = shelf();
    loop {
        let (family, lines, tall, sharp) = {
            let mut shelf = shelf.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if let Some((family, lines)) = shelf.wanted.pop_front() {
                    break (family, lines, shelf.tall, shelf.sharp);
                }
                shelf = changed.wait(shelf).unwrap_or_else(|e| e.into_inner());
            }
        };
        // (A font file that can't be read through is a font with no
        // name of its own to show, and the rest are still set.)
        let setting = || set(&family, &family, lines, tall, sharp, document::fonts());
        let sample = std::panic::catch_unwind(setting).ok().flatten();
        let mut shelf = shelf.lock().unwrap_or_else(|e| e.into_inner());
        if (shelf.tall, shelf.sharp) == (tall, sharp) {
            shelf.made.insert(family, sample.map(Arc::new));
        }
        let ctx = shelf.ctx.clone();
        drop(shelf);
        if let Some(ctx) = ctx {
            ctx.request_repaint();
        }
    }
}

/// A sample as a picture to paint: white, as much there as the name
/// covers, to be given the color of the words where it's painted.
pub fn picture(sample: &Sample) -> egui::ColorImage {
    let mut picture = egui::ColorImage::filled(sample.size, egui::Color32::TRANSPARENT);
    for (point, covered) in picture.pixels.iter_mut().zip(&sample.cover) {
        *point = egui::Color32::from_white_alpha(*covered);
    }
    picture
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(family: &str, lines: bool, sharp: f32) -> Option<Sample> {
        set(family, family, lines, 28.0, sharp, document::fonts())
    }

    /// How much of a sample is covered at all.
    fn inked(sample: &Sample) -> usize {
        sample.cover.iter().filter(|covered| **covered > 0).count()
    }

    #[test]
    fn a_fonts_name_is_set_in_the_font_itself() {
        // Two of Broidy's own, with outlines: each as tall as its row,
        // as wide as its name comes to, with letters in it, and not the
        // other's.
        let (script, plain) = (
            name("Sacramento", false, 2.0).unwrap(),
            name("Oswald", false, 2.0).unwrap(),
        );
        for sample in [&script, &plain] {
            assert_eq!(sample.size[1], 56);
            assert_eq!(sample.cover.len(), sample.size[0] * sample.size[1]);
            assert!(sample.size[0] > 60 && sample.size[0] < 400, "{:?}", sample.size);
            assert!(inked(sample) > 300, "{}", inked(sample));
        }
        assert!(script != plain);
        // The same words in the two aren't the same picture: it's the
        // font that's shown, not the name alone.
        let words = |family: &str| set("Broidy", family, false, 28.0, 2.0, document::fonts()).unwrap();
        assert!(words("Sacramento") != words("Oswald"));
        // Its letters stand in the row: clear of its top and its foot,
        // and of its two ends.
        let rows = |sample: &Sample, row: usize| {
            let wide = sample.size[0];
            sample.cover[row * wide..(row + 1) * wide]
                .iter()
                .any(|covered| *covered > 0)
        };
        assert!(!rows(&plain, 0) && !rows(&plain, 55), "top and foot");
        let ends = |sample: &Sample, across: usize| {
            (0..sample.size[1]).any(|row| sample.cover[row * sample.size[0] + across] > 0)
        };
        assert!(!ends(&plain, 0) && !ends(&plain, plain.size[0] - 1), "ends");
        // On a screen half as sharp, half the size.
        let coarse = name("Oswald", false, 1.0).unwrap();
        assert_eq!(coarse.size[1], 28);
        assert!((coarse.size[0] as f64 - plain.size[0] as f64 / 2.0).abs() <= 2.0);
    }

    #[test]
    fn a_font_of_single_lines_has_its_name_drawn_with_a_pen() {
        for family in document::line_fonts() {
            let sample = name(family, true, 2.0).unwrap_or_else(|| panic!("{family}"));
            assert!(inked(&sample) > 200, "{family}: {}", inked(&sample));
            // (Filled, lines with nothing in them would show nothing,
            // or next to nothing.)
            let filled = name(family, false, 2.0).map_or(0, |sample| inked(&sample));
            assert!(inked(&sample) > filled, "{family}: {} {filled}", inked(&sample));
        }
    }

    #[test]
    fn a_font_without_the_letters_of_a_name_has_none_to_show() {
        // (Oswald has no letters of Japanese.)
        assert_eq!(set("日本語", "Oswald", false, 28.0, 2.0, document::fonts()), None);
        assert_eq!(
            set("Oswald 日本語", "Oswald", false, 28.0, 2.0, document::fonts()),
            None
        );
        assert_eq!(name("Nowhere Sans", false, 2.0), None);
        assert_eq!(set("   ", "Oswald", false, 28.0, 2.0, document::fonts()), None);
    }

    #[test]
    fn a_sample_is_a_picture_as_much_there_as_its_letters_cover() {
        let sample = Sample {
            size: [3, 1],
            cover: vec![0, 128, 255],
        };
        let picture = picture(&sample);
        assert_eq!(picture.size, [3, 1]);
        assert_eq!(picture.pixels[0], egui::Color32::TRANSPARENT);
        assert_eq!(picture.pixels[1].a(), 128);
        assert_eq!(picture.pixels[2], egui::Color32::WHITE);
    }
}
