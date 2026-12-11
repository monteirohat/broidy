//! The density heatmap: where a design is heavy with thread, shown over
//! its stitches on the cloth.
//!
//! The engine counts the thread that lies on each square millimetre of
//! cloth ([`broidy_engine::checks::density_map`]); here each square is
//! given a color by how much that is, on one ramp from pale to dark red,
//! and the squares are laid over the cloth as a picture, smoothed from
//! one to the next. The ramp ends where the engine finds stitching too
//! dense to sew well ([`DENSE`]): what the Issues list warns of is what
//! the map shows darkest.
//!
//! A legend in a corner of the cloth's room says what the colors stand
//! for, and how much thread there is under the pointer (or, with the
//! pointer elsewhere, at the heaviest place).

use crate::document::Document;
use crate::theme::{self, MEDIUM, SEMIBOLD};
use crate::words::words;
use broidy_engine::checks::{DENSE, DensityMap, density_map};
use broidy_engine::geom::Point;
use eframe::egui::epaint::{Mesh, Vertex, WHITE_UV};
use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, TextureHandle,
    TextureOptions, pos2, vec2,
};

/// The ramp: the color at each of these amounts of thread, mm over a
/// square millimetre, from none to too dense. One hue, lighter to
/// darker all the way, so more thread always reads as more.
pub const RAMP: [(f64, Color32); 5] = [
    (0.0, Color32::from_rgb(0xFE, 0xF0, 0xD9)),
    (DENSE * 0.25, Color32::from_rgb(0xFD, 0xCC, 0x8A)),
    (DENSE * 0.5, Color32::from_rgb(0xFC, 0x8D, 0x59)),
    (DENSE * 0.75, Color32::from_rgb(0xE3, 0x4A, 0x33)),
    (DENSE, Color32::from_rgb(0xB3, 0x00, 0x00)),
];
/// A square shows in full from this much thread on; with less, it
/// fades toward nothing.
const SHOWS_FROM: f64 = 1.5;
/// How much of what's under it a square covers, at most.
const COVERS: f32 = 0.94;
/// The legend: how wide at least, how far from the corner of the cloth's room,
/// and how tall its bar is.
const LEGEND: f32 = 208.0;
const FROM_CORNER: f32 = 12.0;
const BAR: f32 = 8.0;

/// The color of this much thread over a square millimetre.
pub fn ink(thread: f64) -> Color32 {
    let thread = thread.clamp(0.0, DENSE);
    let k = (RAMP.iter().rposition(|(from, _)| *from <= thread))
        .unwrap_or(0)
        .min(RAMP.len() - 2);
    let ((from, low), (to, high)) = (RAMP[k], RAMP[k + 1]);
    let along = ((thread - from) / (to - from)) as f32;
    let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * along).round() as u8;
    Color32::from_rgb(mix(low.r(), high.r()), mix(low.g(), high.g()), mix(low.b(), high.b()))
}

/// The map of a design as it was last made a picture.
struct Made {
    /// Which working out of the design's stitches it's of (see
    /// [`Document::planned`]).
    planned: u64,
    map: DensityMap,
    picture: Option<TextureHandle>,
}

/// The heatmap, kept from one drawing to the next.
#[derive(Default)]
pub struct Heat {
    made: Option<Made>,
    /// Where its legend was drawn last, while it's shown.
    legend: Option<Rect>,
}

impl Heat {
    /// The map of the design as it's sewn now: counted again once its
    /// stitches are worked out again.
    fn of(&mut self, ctx: &egui::Context, document: &Document) -> &Made {
        let planned = document.planned();
        if self.made.as_ref().is_none_or(|made| made.planned != planned) {
            let map = density_map(&document.plan);
            let picture = (map.columns > 0 && map.rows > 0).then(|| {
                let mut squares = ColorImage::filled([map.columns, map.rows], Color32::TRANSPARENT);
                for (square, thread) in squares.pixels.iter_mut().zip(&map.thread) {
                    let shows = (thread / SHOWS_FROM).min(1.0) as f32 * COVERS;
                    *square = ink(*thread).gamma_multiply(shows);
                }
                ctx.load_texture("density", squares, TextureOptions::LINEAR)
            });
            self.made = Some(Made { planned, map, picture });
        }
        self.made.as_ref().expect("it was just made")
    }

    /// How much thread lies on the square millimetre `at` is in, mm; and
    /// on the heaviest of them all. As the map was last drawn.
    pub fn at(&self, at: Point) -> f64 {
        self.made.as_ref().map_or(0.0, |made| made.map.at(at))
    }

    pub fn heaviest(&self) -> Option<f64> {
        (self.made.as_ref())
            .and_then(|made| made.map.heaviest())
            .map(|(_, thread)| thread)
    }

    /// Where the legend was drawn last: nowhere, while the map isn't
    /// shown or the cloth's room is too small for it.
    pub fn legend_shown(&self) -> Option<Rect> {
        self.legend
    }

    /// The map isn't shown: its legend is nowhere.
    pub fn put_away(&mut self) {
        self.legend = None;
    }

    /// Lays the map over the cloth. `on_screen` says where on the
    /// screen a point of the cloth is.
    pub fn show(&mut self, painter: &Painter, document: &Document, on_screen: impl Fn(Point) -> Pos2) {
        let made = self.of(painter.ctx(), document);
        let Some(picture) = &made.picture else {
            return;
        };
        let (map, origin) = (&made.map, made.map.origin);
        let far = Point::new(origin.x + map.columns as f64, origin.y + map.rows as f64);
        let over = Rect::from_min_max(on_screen(origin), on_screen(far));
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        painter.image(picture.id(), over, whole, Color32::WHITE);
    }

    /// The legend, in the upper right corner of the cloth's room: what
    /// it is, how much thread there is `here` (under the pointer, where
    /// that's over the cloth; the heaviest place's, otherwise), the
    /// ramp with its amounts under it, and what they're amounts of.
    pub fn legend(&mut self, painter: &Painter, view: Rect, here: Option<f64>) {
        let colors = theme::palette(painter.ctx());
        let said = words();
        // (As wide as what its amounts are of needs, in the language
        // it's said in.)
        let measure = painter.layout_no_wrap(
            said.density_measure.replace("{}", &said.figure(DENSE, 0)),
            theme::regular(10.0),
            colors.text_secondary,
        );
        let wide = LEGEND.max(measure.size().x + 24.0);
        let card = Rect::from_min_size(
            pos2(view.right() - FROM_CORNER - wide, view.top() + FROM_CORNER),
            vec2(wide, 78.0),
        );
        self.legend = view.contains_rect(card).then_some(card);
        if self.legend.is_none() {
            return;
        }
        painter.rect_filled(card, CornerRadius::same(8), colors.popover);
        painter.rect_stroke(
            card,
            CornerRadius::same(8),
            Stroke::new(1.0, colors.divider),
            StrokeKind::Inside,
        );
        let (left, right) = (card.left() + 12.0, card.right() - 12.0);
        let title = card.top() + 16.0;
        painter.text(
            pos2(left, title),
            Align2::LEFT_CENTER,
            said.density_heatmap,
            theme::font(11.5, SEMIBOLD),
            colors.text,
        );
        let told = match here {
            Some(thread) => Some(said.density_here.replace("{}", &said.figure(thread, 1))),
            None => (self.heaviest()).map(|thread| said.density_most.replace("{}", &said.figure(thread, 1))),
        };
        if let Some(told) = told {
            painter.text(
                pos2(right, title),
                Align2::RIGHT_CENTER,
                told,
                theme::font(11.0, MEDIUM),
                colors.text,
            );
        }
        // The ramp, from none at the left to too dense at the right.
        let bar = Rect::from_min_max(pos2(left, card.top() + 29.0), pos2(right, card.top() + 29.0 + BAR));
        let x = |thread: f64| bar.left() + bar.width() * (thread / DENSE) as f32;
        let mut ramp = Mesh::default();
        for (thread, ink) in RAMP {
            for y in [bar.top(), bar.bottom()] {
                ramp.vertices.push(Vertex {
                    pos: pos2(x(thread), y),
                    uv: WHITE_UV,
                    color: ink,
                });
            }
        }
        for k in 0..(RAMP.len() as u32 - 1) {
            let at = k * 2;
            ramp.indices.extend([at, at + 1, at + 2, at + 2, at + 1, at + 3]);
        }
        painter.add(Shape::mesh(ramp));
        painter.rect_stroke(
            bar,
            CornerRadius::ZERO,
            Stroke::new(1.0, Color32::from_black_alpha(40)),
            StrokeKind::Outside,
        );
        // Its amounts, each under its place: the first from the bar's
        // left, the last ("20+") to its right, the rest about theirs.
        for (k, (thread, _)) in RAMP.iter().enumerate() {
            let last = k == RAMP.len() - 1;
            let (anchor, amount) = match k {
                0 => (Align2::LEFT_CENTER, said.figure(*thread, 0)),
                _ if last => (Align2::RIGHT_CENTER, format!("{}+", said.figure(*thread, 0))),
                _ => (Align2::CENTER_CENTER, said.figure(*thread, 0)),
            };
            painter.text(
                pos2(x(*thread), bar.bottom() + 9.0),
                anchor,
                amount,
                theme::regular(10.0),
                colors.text_secondary,
            );
        }
        painter.galley(
            pos2(left, card.bottom() - 12.0 - measure.size().y / 2.0),
            measure,
            colors.text_secondary,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How light a color is, near enough: its luma.
    fn light(ink: Color32) -> f32 {
        0.2126 * f32::from(ink.r()) + 0.7152 * f32::from(ink.g()) + 0.0722 * f32::from(ink.b())
    }

    #[test]
    fn more_thread_is_always_a_darker_color_up_to_too_dense() {
        // At each of the ramp's amounts, its color; between two, one
        // between theirs.
        for (thread, color) in RAMP {
            assert_eq!(ink(thread), color);
        }
        let between = ink(DENSE * 0.375);
        assert!(between.g() < RAMP[1].1.g() && between.g() > RAMP[2].1.g());
        // Darker with every step, from none to too dense.
        let steps: Vec<f32> = (0..=40).map(|k| light(ink(DENSE * f64::from(k) / 40.0))).collect();
        assert!(steps.windows(2).all(|pair| pair[1] < pair[0]), "{steps:?}");
        // Past too dense it's the darkest there is, and less than none
        // is none.
        assert_eq!(ink(DENSE * 3.0), RAMP[4].1);
        assert_eq!(ink(-1.0), RAMP[0].1);
    }
}
