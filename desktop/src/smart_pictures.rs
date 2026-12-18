//! Each eye the Eye Generator makes and each flower the Flower Generator
//! makes, drawn: their styles as they come and their presets, for their
//! bars to show them before one's made. Each is the eye or the flower
//! itself, sewn by the engine and drawn as its thread, on the cloth's
//! color, so what's seen is what a click makes.
//!
//! A picture is drawn once at the size it's shown and kept, off to the
//! side: the bar opens at once, and they come in as they're drawn.

use crate::canvas::NATURAL_CLOTH;
use crate::document;
use crate::gallery;
use crate::theme::{self, MEDIUM};
use crate::widgets;
use broidy_engine::geom::Point;
use broidy_engine::model::{Design, Eye, EyePreset, EyeStyle, Flower, FlowerPreset, FlowerStyle, SmartKind};
use broidy_engine::plan;
use eframe::egui::{
    self, Color32, ColorImage, CornerRadius, Id, Rect, Response, Role, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex};

/// What's drawn: a style's eye as it comes, or a preset's; a style's
/// flower as it comes, or a preset's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Drawn {
    Style(EyeStyle),
    Preset(EyePreset),
    FlowerStyle(FlowerStyle),
    FlowerPreset(FlowerPreset),
}

impl Drawn {
    fn smart(self) -> SmartKind {
        match self {
            Drawn::Style(style) => SmartKind::Eye(Eye::of(style)),
            Drawn::Preset(preset) => SmartKind::Eye(preset.eye(Point::ZERO)),
            Drawn::FlowerStyle(style) => SmartKind::Flower(Flower::of(style)),
            Drawn::FlowerPreset(preset) => SmartKind::Flower(preset.flower(Point::ZERO)),
        }
    }
}

/// The share of the picture what's drawn fills, at most, either way.
const FILLED: f64 = 0.84;

/// The eye or the flower drawn as its thread, `wide` by `tall` pixels,
/// as large as fits: none, where it sews nothing.
pub(crate) fn picture(which: Drawn, (wide, tall): (u32, u32)) -> Option<ColorImage> {
    let mut design = Design::default();
    design.add_smart(which.smart(), "", BTreeMap::new())?;
    let sewn = plan::plan(&design);
    if sewn.stitch_count() == 0 {
        return None;
    }
    let bounds = sewn.bounds();
    let scale = (wide as f64 * FILLED / bounds.width().max(0.1)).min(tall as f64 * FILLED / bounds.height().max(0.1));
    let middle = bounds.center();
    gallery::drawn(
        &document::threads(&sewn),
        (middle.x as f32, middle.y as f32),
        scale as f32,
        (wide, tall),
    )
}

/// A picture asked for: what, and how many pixels wide and tall.
type Asked = (Drawn, u32, u32);

/// The pictures come back from being drawn, for the window to take.
type Back = Arc<Mutex<Vec<(Asked, Option<ColorImage>)>>>;

/// The pictures drawn so far; those asked for and being drawn, off to
/// the side so the window never waits (each is sewn to be drawn); and
/// those come back from being drawn.
#[derive(Clone, Default)]
struct Kept {
    drawn: HashMap<Asked, Option<TextureHandle>>,
    asked: HashSet<Asked>,
    back: Back,
}

/// The picture of `which` to show `size` points large, once it's drawn:
/// asked for the first time it's wanted, and none till it's come back.
fn texture(ui: &Ui, which: Drawn, size: Vec2) -> Option<TextureHandle> {
    let ctx = ui.ctx().clone();
    let points = ctx.pixels_per_point();
    let asked = (
        which,
        (size.x * points).round() as u32,
        (size.y * points).round() as u32,
    );
    let id = Id::unique("smart pictures");
    let (kept, back) = ctx.data(|data| {
        let kept = data.get_temp::<Kept>(id).unwrap_or_default();
        (kept.drawn.get(&asked).cloned(), kept.back)
    });
    if let Some(kept) = kept {
        return kept;
    }
    let come: Vec<_> = std::mem::take(&mut *back.lock().unwrap_or_else(|held| held.into_inner()));
    let come: Vec<(Asked, Option<TextureHandle>)> = (come.into_iter())
        .map(|((which, wide, tall), image)| {
            let name = format!("smart-{which:?}-{wide}x{tall}");
            let made = image.map(|image| ctx.load_texture(name, image, TextureOptions::LINEAR));
            ((which, wide, tall), made)
        })
        .collect();
    let (shown, ask) = ctx.data_mut(|data| {
        let kept = data.get_temp_mut_or_default::<Kept>(id);
        kept.drawn.extend(come);
        let shown = kept.drawn.get(&asked).cloned().flatten();
        let ask = !kept.drawn.contains_key(&asked) && kept.asked.insert(asked);
        (shown, ask.then(|| kept.back.clone()))
    });
    if let Some(back) = ask {
        std::thread::spawn(move || {
            // (One the engine trips over is one with no picture.)
            let image = std::panic::catch_unwind(|| picture(asked.0, (asked.1, asked.2)))
                .ok()
                .flatten();
            back.lock()
                .unwrap_or_else(|held| held.into_inner())
                .push((asked, image));
            ctx.request_repaint();
        });
    }
    shown
}

/// What's drawn, on a piece of cloth: rounded, in the cloth's color.
fn on_cloth(ui: &Ui, which: Drawn, room: Rect) {
    let cloth = Color32::from_rgb(NATURAL_CLOTH.r, NATURAL_CLOTH.g, NATURAL_CLOTH.b);
    let colors = theme::palette(ui.ctx());
    let round = CornerRadius::same(6);
    ui.painter().rect_filled(room, round, cloth);
    ui.painter()
        .rect_stroke(room, round, Stroke::new(1.0, colors.divider), StrokeKind::Inside);
    if let Some(drawn) = texture(ui, which, room.size()) {
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(drawn.id(), room, whole, Color32::WHITE);
    }
}

/// A tile: the eye or the flower drawn over its name, on the accent's wash with the
/// accent round it while it's the one that's set. Room is kept under
/// the picture for so many lines of the name, so that tiles side by
/// side have their pictures as large whatever their names.
pub(crate) fn tile(ui: &mut Ui, which: Drawn, name: &str, on: bool, size: Vec2, lines: u8) -> Response {
    let colors = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let said = name.to_string();
    response.widget_info(move || WidgetInfo::selected(Role::Button, true, on, &said));
    if ui.is_rect_visible(rect) {
        let round = CornerRadius::same(9);
        if on {
            ui.painter().rect_filled(rect, round, colors.accent_wash());
            ui.painter()
                .rect_stroke(rect, round, Stroke::new(1.5, colors.accent), StrokeKind::Inside);
        } else if response.is_pointer_button_down_on() {
            ui.painter().rect_filled(rect, round, colors.pressed_fill());
        } else if response.hovered() {
            ui.painter().rect_filled(rect, round, colors.quiet_fill());
        }
        if response.has_focus() {
            ui.painter()
                .rect_stroke(rect, round, Stroke::new(2.0, colors.accent), StrokeKind::Outside);
        }
        // The picture, 4 in from the sides and the top; the name under
        // it, each of its lines in the middle.
        let named = LINE * f32::from(lines.max(1));
        let room = Rect::from_min_max(
            rect.min + vec2(4.0, 4.0),
            pos2(rect.right() - 4.0, rect.bottom() - named - 6.0),
        );
        on_cloth(ui, which, room);
        let ink = if on { colors.accent } else { colors.text };
        let mut job = egui::text::LayoutJob::simple(name.to_string(), theme::font(11.5, MEDIUM), ink, size.x - 8.0);
        job.halign = egui::Align::Center;
        let galley = ui.painter().layout_job(job);
        ui.painter()
            .galley(pos2(rect.center().x, room.bottom() + 3.0), galley, ink);
    }
    response
}

/// How tall a line of a tile's name is.
const LINE: f32 = 14.0;

/// The button the preset is chosen with: its eye or its flower drawn,
/// its name and a chevron, called "Preset: …" as the box it's in place of was.
pub(crate) fn preset_button(ui: &mut Ui, which: Drawn, label: &str, name: &str, size: Vec2) -> Response {
    let colors = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let said = format!("{label}: {name}");
    response.widget_info(move || WidgetInfo::labeled(Role::ComboBox, true, &said));
    if ui.is_rect_visible(rect) {
        let round = CornerRadius::same(8);
        let ground = if response.is_pointer_button_down_on() {
            colors.pressed_fill()
        } else if response.hovered() {
            colors.quiet_fill()
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, round, ground);
        ui.painter()
            .rect_stroke(rect, round, Stroke::new(1.0, colors.divider), StrokeKind::Inside);
        if response.has_focus() {
            ui.painter()
                .rect_stroke(rect, round, Stroke::new(2.0, colors.accent), StrokeKind::Outside);
        }
        let room = Rect::from_min_size(rect.min + vec2(4.0, 4.0), vec2(size.y * 1.4, size.y - 8.0));
        on_cloth(ui, which, room);
        let font = theme::regular(13.0);
        let at = pos2(room.right() + 8.0, rect.center().y);
        let wide = rect.right() - 24.0 - at.x;
        let fitted = widgets::fitted(ui, name, font, colors.text, wide);
        ui.painter()
            .galley(pos2(at.x, at.y - fitted.size().y / 2.0), fitted, colors.text);
        let chevron = Rect::from_center_size(pos2(rect.right() - 13.0, rect.center().y), Vec2::splat(14.0));
        crate::icons::paint(ui.painter(), crate::icons::Icon::Opened, chevron, colors.icon());
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use broidy_engine::model::FlowerArrangement;

    /// How much of a picture has thread in it.
    fn inked(image: &ColorImage) -> usize {
        image.pixels.iter().filter(|pixel| pixel.a() > 0).count()
    }

    /// How tall the thread is for how wide, in a picture.
    fn shape(image: &ColorImage) -> f64 {
        let [wide, _] = image.size;
        let inked: Vec<(usize, usize)> = (image.pixels.iter().enumerate())
            .filter(|(_, pixel)| pixel.a() > 0)
            .map(|(at, _)| (at % wide, at / wide))
            .collect();
        let reach = |of: fn(&(usize, usize)) -> usize| {
            let (least, most) = (inked.iter().map(of).min().unwrap(), inked.iter().map(of).max().unwrap());
            (most - least + 1) as f64
        };
        reach(|at| at.1) / reach(|at| at.0)
    }

    /// How tall what's drawn is sewn for how wide.
    fn sewn_shape(which: Drawn) -> f64 {
        let mut design = Design::default();
        design.add_smart(which.smart(), "", BTreeMap::new()).expect("made");
        let bounds = plan::plan(&design).bounds();
        bounds.height() / bounds.width()
    }

    #[test]
    fn each_flower_style_and_preset_is_drawn_as_its_flower_and_no_two_alike() {
        let size = (104, 72);
        let all: Vec<Drawn> = (FlowerStyle::ALL.into_iter().map(Drawn::FlowerStyle))
            .chain(FlowerPreset::ALL.into_iter().map(Drawn::FlowerPreset))
            .collect();
        let drawn: Vec<ColorImage> = (all.iter())
            .map(|which| picture(*which, size).unwrap_or_else(|| panic!("{which:?} drawn")))
            .collect();
        for (which, image) in all.iter().zip(&drawn) {
            assert_eq!(image.size, [104, 72]);
            // Thread in it, cloth round it; a head as tall as it's wide.
            // (A tulip's cup, seen from the side, as tall for how wide as
            // it's sewn: since 0.3.17.)
            let share = inked(image) as f64 / (104.0 * 72.0);
            assert!(share > 0.05 && share < 0.9, "{which:?} {share}");
            let cupped =
                matches!(which.smart(), SmartKind::Flower(flower) if flower.arrangement == FlowerArrangement::Cup);
            let like = if cupped { sewn_shape(*which) } else { 1.0 };
            assert!(cupped == (like > 1.2), "{which:?} {like}");
            assert!((shape(image) / like - 1.0).abs() < 0.2, "{which:?} {}", shape(image));
        }
        for (k, image) in drawn.iter().enumerate() {
            for other in &drawn[..k] {
                assert_ne!(image.pixels, other.pixels, "{:?}", all[k]);
            }
        }
    }

    #[test]
    fn each_style_and_preset_is_drawn_as_its_eye_and_no_two_alike() {
        let size = (120, 84);
        let all: Vec<Drawn> = (EyeStyle::ALL.into_iter().map(Drawn::Style))
            .chain(EyePreset::ALL.into_iter().map(Drawn::Preset))
            .collect();
        let drawn: Vec<ColorImage> = (all.iter())
            .map(|which| picture(*which, size).unwrap_or_else(|| panic!("{which:?} drawn")))
            .collect();
        for (which, image) in all.iter().zip(&drawn) {
            assert_eq!(image.size, [120, 84]);
            // Thread in it, and cloth round it: it fills most of one
            // way and stays inside.
            let share = inked(image) as f64 / (120.0 * 84.0);
            assert!(share > 0.05 && share < 0.9, "{which:?} {share}");
        }
        for (k, image) in drawn.iter().enumerate() {
            for other in &drawn[..k] {
                assert_ne!(image.pixels, other.pixels, "{:?}", all[k]);
            }
        }
        // Each as it is, made as large as fits: a closed eye low for
        // how wide it is, an open one not.
        let shaped = |which| shape(&drawn[all.iter().position(|each| *each == which).unwrap()]);
        let (closed, open) = (
            shaped(Drawn::Style(EyeStyle::Sleeping)),
            shaped(Drawn::Style(EyeStyle::Cute)),
        );
        assert!(closed < 0.6 * open, "{closed} {open}");
    }
}
