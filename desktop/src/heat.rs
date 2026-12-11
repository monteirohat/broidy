//! The density heatmap: where a design is heavy with thread, shown over
//! its stitches on the cloth.
//!
//! The engine counts the thread there is in the square millimetre round
//! each quarter of a millimetre of cloth
//! ([`broidy_engine::checks::density_map_fine`]); here each of those
//! squares is given the engine's color for that much, on one ramp from
//! pale to dark red, and the squares are laid over the cloth as a
//! picture, smoothed from one to the next. The ramp ends where the
//! engine finds stitching too dense to sew well ([`DENSE`]): what the
//! Issues list warns of is what the map shows darkest, and it's found
//! on this same map, so the two say one number.
//!
//! A ring marks the heaviest place. A legend in a corner of the cloth's
//! room says what the colors stand for, and how much thread there is
//! under the pointer (or, with the pointer elsewhere, at the heaviest
//! place, beside its ring).

use crate::document::Document;
use crate::theme::{self, MEDIUM, SEMIBOLD};
use crate::words::words;
use broidy_engine::checks::{DENSE, DENSITY_RAMP, DensityMap, density_color, density_map, density_map_fine};
use broidy_engine::geom::Point;
use eframe::egui::epaint::{Mesh, Vertex, WHITE_UV};
use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, TextureHandle,
    TextureOptions, pos2, vec2,
};

/// A square shows in full from this much thread on; with less, it
/// fades toward nothing.
const SHOWS_FROM: f64 = 1.5;
/// How much of what's under it a square covers, at most.
const COVERS: f32 = 0.94;
/// The legend: how wide at least, how far from the corner of the cloth's
/// room, and how tall its bar is.
const LEGEND: f32 = 208.0;
const FROM_CORNER: f32 = 12.0;
const BAR: f32 = 8.0;
/// The mark round the heaviest place: how far across on the cloth, and
/// in the legend; a dark line with a white one under it, to show on any
/// of the ramp's colors and on the cloth.
const MARK: f32 = 16.0;
const MARK_SAID: f32 = 9.0;
const MARK_INK: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x1E);

/// The color of this much thread to the square millimetre: the
/// engine's ramp (see [`DENSITY_RAMP`]).
pub fn ink(thread: f64) -> Color32 {
    let color = density_color(thread);
    Color32::from_rgb(color.r, color.g, color.b)
}

/// The mark: a ring `across`, round `at`.
fn ring(painter: &Painter, at: Pos2, across: f32) {
    let wide = if across >= MARK { 1.5 } else { 1.25 };
    painter.circle_stroke(
        at,
        across / 2.0,
        Stroke::new(wide + 2.0, Color32::from_white_alpha(235)),
    );
    painter.circle_stroke(at, across / 2.0, Stroke::new(wide, MARK_INK));
}

/// The map of a design as it was last made a picture.
struct Made {
    /// Which working out of the design's stitches it's of (see
    /// [`Document::planned`]).
    planned: u64,
    map: DensityMap,
    /// Its heaviest place, and the thread there.
    heaviest: Option<(Point, f64)>,
    picture: Option<TextureHandle>,
}

/// The heatmap, kept from one drawing to the next.
#[derive(Default)]
pub struct Heat {
    made: Option<Made>,
    /// Where its legend was drawn last, and the mark round the heaviest
    /// place, while they're shown.
    legend: Option<Rect>,
    mark: Option<Pos2>,
}

impl Heat {
    /// The map of the design as it's sewn now: counted again once its
    /// stitches are worked out again. In squares a quarter of a
    /// millimetre across; of a design too large for a picture of that
    /// many, a millimetre.
    fn of(&mut self, ctx: &egui::Context, document: &Document) -> &Made {
        let planned = document.planned();
        if self.made.as_ref().is_none_or(|made| made.planned != planned) {
            let most = ctx.input(|input| input.max_texture_side);
            let fine = density_map_fine(&document.plan);
            let map = if fine.columns.max(fine.rows) <= most {
                fine
            } else {
                density_map(&document.plan)
            };
            let picture = (map.columns > 0 && map.rows > 0).then(|| {
                let mut squares = ColorImage::filled([map.columns, map.rows], Color32::TRANSPARENT);
                for (square, thread) in squares.pixels.iter_mut().zip(&map.thread) {
                    let shows = (thread / SHOWS_FROM).min(1.0) as f32 * COVERS;
                    *square = ink(*thread).gamma_multiply(shows);
                }
                ctx.load_texture("density", squares, TextureOptions::LINEAR)
            });
            let heaviest = map.heaviest().filter(|(_, thread)| *thread > 0.0);
            self.made = Some(Made {
                planned,
                map,
                heaviest,
                picture,
            });
        }
        self.made.as_ref().expect("it was just made")
    }

    /// How much thread there is in the square millimetre round `at`, mm;
    /// and round the heaviest place of all, with where that is. As the
    /// map was last drawn.
    pub fn at(&self, at: Point) -> f64 {
        self.made.as_ref().map_or(0.0, |made| made.map.at(at))
    }

    pub fn heaviest(&self) -> Option<(Point, f64)> {
        self.made.as_ref().and_then(|made| made.heaviest)
    }

    /// How long a side of the map's squares is, mm, once there's a map.
    pub fn side(&self) -> Option<f64> {
        self.made.as_ref().map(|made| made.map.side)
    }

    /// Where the legend was drawn last: nowhere, while the map isn't
    /// shown or the cloth's room is too small for it. And the middle of
    /// the mark round the heaviest place: nowhere, with nothing sewn.
    pub fn legend_shown(&self) -> Option<Rect> {
        self.legend
    }

    pub fn mark_shown(&self) -> Option<Pos2> {
        self.mark
    }

    /// The map isn't shown: its legend and its mark are nowhere.
    pub fn put_away(&mut self) {
        (self.legend, self.mark) = (None, None);
    }

    /// Lays the map over the cloth, and over it a ring round the
    /// heaviest place. `on_screen` says where on the screen a point of
    /// the cloth is.
    pub fn show(&mut self, painter: &Painter, document: &Document, on_screen: impl Fn(Point) -> Pos2) {
        let made = self.of(painter.ctx(), document);
        let heaviest = made.heaviest;
        if let Some(picture) = &made.picture {
            let (map, origin) = (&made.map, made.map.origin);
            let far = Point::new(
                origin.x + map.columns as f64 * map.side,
                origin.y + map.rows as f64 * map.side,
            );
            let over = Rect::from_min_max(on_screen(origin), on_screen(far));
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            painter.image(picture.id(), over, whole, Color32::WHITE);
        }
        self.mark = heaviest.map(|(at, _)| on_screen(at));
        if let Some(at) = self.mark {
            ring(painter, at, MARK);
        }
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
            None => (self.heaviest()).map(|(_, thread)| said.density_most.replace("{}", &said.figure(thread, 1))),
        };
        if let Some(told) = told {
            let written = painter.text(
                pos2(right, title),
                Align2::RIGHT_CENTER,
                told,
                theme::font(11.0, MEDIUM),
                colors.text,
            );
            // (Before the heaviest place's, the mark it has on the cloth.)
            if here.is_none() {
                ring(painter, pos2(written.left() - 5.0 - MARK_SAID / 2.0, title), MARK_SAID);
            }
        }
        // The ramp, from none at the left to too dense at the right.
        let bar = Rect::from_min_max(pos2(left, card.top() + 29.0), pos2(right, card.top() + 29.0 + BAR));
        let x = |thread: f64| bar.left() + bar.width() * (thread / DENSE) as f32;
        let mut ramp = Mesh::default();
        for (thread, color) in DENSITY_RAMP {
            let ink = Color32::from_rgb(color.r, color.g, color.b);
            for y in [bar.top(), bar.bottom()] {
                ramp.vertices.push(Vertex {
                    pos: pos2(x(thread), y),
                    uv: WHITE_UV,
                    color: ink,
                });
            }
        }
        for k in 0..(DENSITY_RAMP.len() as u32 - 1) {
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
        for (k, (thread, _)) in DENSITY_RAMP.iter().enumerate() {
            let last = k == DENSITY_RAMP.len() - 1;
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
