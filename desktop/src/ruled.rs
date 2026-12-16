//! Guides: lines ruled straight across the cloth, level or upright, to
//! put things by. One is dragged out of a ruler (a level one out of the
//! top ruler, an upright one out of the left); with the arrow it's
//! taken elsewhere, or back onto a ruler, where it's gone. What's moved
//! or resized is taken to them as it is into line with other objects
//! (see `work`). They're there while the rulers are, and kept with the
//! design as how it's shown.

use crate::canvas::Canvas;
use crate::document::Document;
use crate::theme::{self, MEDIUM, Palette};
use crate::tools::Tool;
use crate::unit::Unit;
use crate::words::words;
use broidy_engine::geom::pt;
use broidy_engine::model::Ruled;
use eframe::egui::{self, Color32, CursorIcon, Key, Painter, PointerButton, Pos2, Rect, Response, Stroke, Ui, pos2};

/// The color of a guide.
const GUIDE: Color32 = Color32::from_rgb(0x00, 0xA6, 0xD6);
/// How near a guide the arrow takes it, points of the screen.
const NEAR: f32 = 4.0;

/// A guide held by the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Held {
    upright: bool,
    /// Where the pointer has it, mm.
    at: f64,
    /// Which of the design's it is: none, one just dragged out of a
    /// ruler.
    which: Option<usize>,
    /// The pointer is off the cloth's room, on a ruler: let go there,
    /// it's gone.
    off: bool,
}

/// The guides on the cloth of one tab.
#[derive(Debug, Default)]
pub(crate) struct Ruling {
    /// The rulers are shown, and the guides with them.
    shown: bool,
    held: Option<Held>,
}

impl Ruling {
    /// The guides things are put by: the design's while they're shown,
    /// less one that's held.
    pub(crate) fn in_force(&self, document: &Document) -> Vec<Ruled> {
        if !self.shown {
            return Vec::new();
        }
        let held = self.held.and_then(|held| held.which);
        (document.design.view.ruled.iter().enumerate())
            .filter(|(which, _)| Some(*which) != held)
            .map(|(_, ruled)| *ruled)
            .collect()
    }
}

impl Canvas {
    /// The guide the pointer holds, where it has it: none, with none
    /// held, or with it over a ruler, where it's let go of for good.
    pub(crate) fn ruling(&self) -> Option<Ruled> {
        (self.ruled.held.filter(|held| !held.off)).map(|held| Ruled {
            upright: held.upright,
            at: held.at,
        })
    }

    /// What the pointer does to the guides, with the rulers `shown`:
    /// pressed on a ruler it draws one out, and pressed with the arrow
    /// on one that's on bare cloth it takes it. Whether the pointer is
    /// theirs, and so not the tool's in hand.
    pub(crate) fn rule(
        &mut self,
        ui: &Ui,
        response: &Response,
        document: &mut Document,
        tool: Tool,
        shown: bool,
    ) -> bool {
        self.ruled.shown = shown;
        if !shown {
            self.ruled.held = None;
            return false;
        }
        let (stream, down, space) = ui.input(|input| {
            let stream: Vec<(Pos2, Option<bool>)> = (input.events.iter())
                .filter_map(|event| match event {
                    egui::Event::PointerMoved(at) => Some((*at, None)),
                    egui::Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        ..
                    } => Some((*pos, Some(*pressed))),
                    _ => None,
                })
                .collect();
            (stream, input.pointer.primary_down(), input.key_down(Key::Space))
        });
        // (Pressed and let go within the one frame, it's a click. With
        // the Hand, or Space held, the pointer drags the cloth.)
        let ours = response.is_pointer_button_down_on() || response.clicked();
        let free = ours && !space && tool != Tool::Hand && self.is_idle();
        let mut theirs = self.ruled.held.is_some();
        for (at, pressed) in stream {
            match pressed {
                Some(true) if free && self.ruled.held.is_none() => {
                    self.ruled.held = (self.out_of_a_ruler(at, response.rect)).or_else(|| {
                        let taken = self.ruled_at(at, tool, document)?;
                        let ruled = document.design.view.ruled.get(taken)?;
                        Some(Held {
                            upright: ruled.upright,
                            at: ruled.at,
                            which: Some(taken),
                            off: false,
                        })
                    });
                    theirs |= self.ruled.held.is_some();
                }
                Some(true) => {}
                None => self.rule_to(at),
                Some(false) => {
                    self.rule_to(at);
                    self.let_go_of_ruled(document);
                }
            }
        }
        if !down {
            // Let go of out of sight.
            self.let_go_of_ruled(document);
        }
        if let Some(held) = self.ruled.held {
            ui.ctx().set_cursor_icon(pointer(held.upright));
        }
        theirs
    }

    /// The pointer over a guide the arrow would take: it says which way
    /// the guide goes. (After the tool in hand has said its own.)
    pub(crate) fn point_at_ruled(&self, ui: &Ui, response: &Response, document: &Document, tool: Tool) {
        if !self.ruled.shown || self.ruled.held.is_some() || !self.is_idle() {
            return;
        }
        let over = (response.hover_pos())
            .and_then(|at| self.ruled_at(at, tool, document))
            .and_then(|which| document.design.view.ruled.get(which));
        if let Some(ruled) = over {
            ui.ctx().set_cursor_icon(pointer(ruled.upright));
        }
    }

    /// A guide drawn out of the ruler a place of the screen is on: a
    /// level one out of the top ruler, an upright one out of the left.
    /// None, off the rulers, or in the corner where they meet.
    fn out_of_a_ruler(&self, at: Pos2, whole: Rect) -> Option<Held> {
        let (above, beside) = (at.y < self.view.top(), at.x < self.view.left());
        if !whole.contains(at) || above == beside {
            return None;
        }
        let p = self.place(at);
        Some(Held {
            upright: beside,
            at: if beside { p.x } else { p.y },
            which: None,
            off: true,
        })
    }

    /// Which of the design's guides the arrow takes at a place of the
    /// screen: the nearest within reach, where it's on bare cloth (on
    /// an object, or on a handle of what's picked, that's what's
    /// taken). None with another tool in hand.
    fn ruled_at(&self, at: Pos2, tool: Tool, document: &Document) -> Option<usize> {
        if !matches!(tool, Tool::Select | Tool::Nodes) || !self.view.contains(at) || !self.on_bare_cloth(at, document) {
            return None;
        }
        (document.design.view.ruled.iter().enumerate())
            .map(|(which, ruled)| (which, self.off_ruled(*ruled, at)))
            .filter(|(_, off)| *off <= NEAR)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(which, _)| which)
    }

    /// How far from a guide a place of the screen is, points.
    fn off_ruled(&self, ruled: Ruled, at: Pos2) -> f32 {
        let on = self.spot(pt(ruled.at, ruled.at));
        if ruled.upright {
            (on.x - at.x).abs()
        } else {
            (on.y - at.y).abs()
        }
    }

    /// The guide held goes where the pointer is (to a hundredth of a
    /// millimetre).
    fn rule_to(&mut self, at: Pos2) {
        let (p, on) = (self.place(at), self.view.contains(at));
        if let Some(held) = &mut self.ruled.held {
            let to = if held.upright { p.x } else { p.y };
            held.at = (to * 100.0).round() / 100.0;
            held.off = !on;
        }
    }

    /// The guide held is let go: over the cloth it's put there; over a
    /// ruler, it's gone.
    fn let_go_of_ruled(&mut self, document: &mut Document) {
        let Some(held) = self.ruled.held.take() else {
            return;
        };
        match (held.which, held.off) {
            (None, false) => document.rule(held.upright, held.at),
            (Some(which), false) => document.rule_again(which, held.at),
            (Some(which), true) => document.unrule(which),
            (None, true) => {}
        }
    }

    /// The guides, across all of the cloth's room, and the one held
    /// where the pointer has it, with how far along the ruler that is.
    pub(crate) fn ruled_lines(&self, painter: &Painter, document: &Document, colors: &Palette, unit: Unit) {
        if !self.ruled.shown {
            return;
        }
        let line = Stroke::new(1.0, GUIDE);
        let draw = |ruled: Ruled| {
            let on = self.spot(pt(ruled.at, ruled.at));
            match ruled.upright {
                true => painter.vline(on.x.round() + 0.5, self.view.y_range(), line),
                false => painter.hline(self.view.x_range(), on.y.round() + 0.5, line),
            };
        };
        self.ruled.in_force(document).into_iter().for_each(draw);
        let Some(held) = self.ruling() else {
            return;
        };
        draw(held);
        // How far along the ruler, beside the ruler it's read on.
        let figure = words().figure(unit.of(held.at), unit.places());
        let galley = painter.layout_no_wrap(figure, theme::font(10.0, MEDIUM), colors.text);
        let on = self.spot(pt(held.at, held.at));
        let corner = match held.upright {
            true => pos2(on.x + 6.0, self.view.top() + 6.0),
            false => pos2(self.view.left() + 6.0, on.y - galley.size().y - 8.0),
        };
        let tag = Rect::from_min_size(corner, galley.size()).expand2(egui::vec2(5.0, 2.0));
        painter.rect_filled(tag, 4.0, colors.ruler);
        painter.galley(corner, galley, colors.text);
    }
}

/// The pointer for a guide: it goes across a level one, and up and
/// down an upright one.
fn pointer(upright: bool) -> CursorIcon {
    if upright {
        CursorIcon::ResizeHorizontal
    } else {
        CursorIcon::ResizeVertical
    }
}
