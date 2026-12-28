//! Guides: lines ruled straight across the cloth, level or upright, to
//! put things by. One is dragged out of a ruler (a level one out of the
//! top ruler, an upright one out of the left); with the arrow it's
//! taken elsewhere, or back onto a ruler, where it's gone, and with
//! Shift held it's turned about the place it was last let go. What's
//! moved or resized is taken to those that aren't turned as it is into
//! line with other objects (see `work`). They're there while View ›
//! Guides is on, the rulers shown or not (with none, there's nothing to
//! draw a new one out of), and kept with the design as how it's shown.

use crate::canvas::Canvas;
use crate::document::Document;
use crate::theme::{self, MEDIUM, Palette};
use crate::tools::Tool;
use crate::unit::Unit;
use crate::words::words;
use broidy_engine::model::Ruled;
use eframe::egui::{
    self, Color32, CursorIcon, Key, Modifiers, Painter, PointerButton, Pos2, Rect, Response, Stroke, Ui, pos2,
};

/// The color of a guide.
const GUIDE: Color32 = Color32::from_rgb(0x00, 0xA6, 0xD6);
/// How near a guide the arrow takes it, points of the screen.
const NEAR: f32 = 4.0;
/// A guide is turned a whole number of degrees; and within so many of
/// one of the angles so far apart (level, upright, and four between),
/// to that one.
const KEPT: (f64, f64) = (2.0, 15.0);
/// How near the place it's turned about the pointer turns nothing, mm.
const TOO_NEAR: f64 = 0.5;

/// A guide held by the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Held {
    /// As the pointer has it.
    ruled: Ruled,
    /// Which of the design's it is: none, one just dragged out of a
    /// ruler.
    which: Option<usize>,
    /// The pointer is off the cloth's room, on a ruler: let go there,
    /// it's gone.
    off: bool,
    /// It was taken with Shift held: it's turned, and not taken
    /// elsewhere.
    turning: bool,
}

/// The guides on the cloth of one tab.
#[derive(Debug, Default)]
pub(crate) struct Ruling {
    /// The guides are shown: View › Guides is on.
    shown: bool,
    held: Option<Held>,
}

impl Ruling {
    /// The design's guides while they're shown, less one that's held.
    fn lying(&self, document: &Document) -> Vec<Ruled> {
        if !self.shown {
            return Vec::new();
        }
        let held = self.held.and_then(|held| held.which);
        (document.design.view.ruled.iter().enumerate())
            .filter(|(which, _)| Some(*which) != held)
            .map(|(_, ruled)| *ruled)
            .collect()
    }

    /// The guides things are put by: those that lie level or upright.
    /// (One that's turned is to see, and nothing's taken to it.)
    pub(crate) fn in_force(&self, document: &Document) -> Vec<Ruled> {
        let mut lying = self.lying(document);
        lying.retain(Ruled::is_straight);
        lying
    }
}

/// A turn as a guide keeps it, degrees: whole, to one of the angles
/// kept to where it's near one, and from over −90 to 90.
fn kept(turn: f64) -> f64 {
    let (within, apart) = KEPT;
    let mut turn = turn.round();
    let near = (turn / apart).round() * apart;
    if (turn - near).abs() <= within {
        turn = near;
    }
    turn -= (turn / 180.0).floor() * 180.0;
    if turn > 90.0 { turn - 180.0 } else { turn }
}

impl Canvas {
    /// Whether the pointer holds a guide.
    pub(crate) fn holds_ruled(&self) -> bool {
        self.ruled.held.is_some()
    }

    /// The guide the pointer holds is given up (see
    /// [`Canvas::give_up`]): it isn't put anywhere. Whether one was held.
    pub(crate) fn drop_ruled(&mut self) -> bool {
        self.ruled.held.take().is_some()
    }

    /// The guide the pointer holds, as it has it: none, with none
    /// held, or with it over a ruler, where it's let go of for good.
    pub(crate) fn ruling(&self) -> Option<Ruled> {
        (self.ruled.held.filter(|held| !held.off)).map(|held| held.ruled)
    }

    /// What the pointer does to the guides, with them `shown`: pressed
    /// on a ruler it draws one out, and pressed with the arrow on one
    /// that's on bare cloth it takes it, to turn it where Shift is
    /// held; let go off the cloth's room (on a ruler, or out of the
    /// work area), it's gone. Hidden, it does nothing to them. Whether
    /// the pointer is theirs, and so not the tool's in hand.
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
        let (stream, down, space, shift) = ui.input(|input| {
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
            (
                stream,
                input.pointer.primary_down(),
                input.key_down(Key::Space),
                input.modifiers.shift,
            )
        });
        // (Pressed and let go within the one frame, it's a click. With
        // the Hand, or Space held, the pointer drags the cloth.)
        let ours = response.is_pointer_button_down_on() || response.clicked();
        let free = ours && !space && tool != Tool::Hand && self.is_idle();
        // (Undo's keys give up the guide that's held, as they do
        // anything the pointer holds on the cloth, and Redo's do nothing
        // while one is: since 0.4.1. Taken off the cloth, it stays
        // where it was; drawn out of a ruler, there's none.)
        if self.ruled.held.is_some() && self.has_the_keys(ui) {
            let redo = ui.input_mut(|input| input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z));
            let undo = ui.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::Z));
            if undo && !redo {
                self.undo(document);
            }
        }
        let mut theirs = self.ruled.held.is_some();
        for (at, pressed) in stream {
            match pressed {
                Some(true) if free && self.ruled.held.is_none() => {
                    self.ruled.held = (self.out_of_a_ruler(at, response.rect)).or_else(|| {
                        let taken = self.ruled_at(at, tool, document)?;
                        let ruled = document.design.view.ruled.get(taken)?;
                        Some(Held {
                            ruled: *ruled,
                            which: Some(taken),
                            off: false,
                            turning: shift,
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
            ui.ctx().set_cursor_icon(pointer(held.ruled, held.turning));
        }
        theirs
    }

    /// The pointer over a guide the arrow would take: it says which way
    /// the guide is taken, or, with Shift held, that it's turned.
    /// (After the tool in hand has said its own.)
    pub(crate) fn point_at_ruled(&self, ui: &Ui, response: &Response, document: &Document, tool: Tool) {
        if !self.ruled.shown || self.ruled.held.is_some() || !self.is_idle() {
            return;
        }
        let over = (response.hover_pos())
            .and_then(|at| self.ruled_at(at, tool, document))
            .and_then(|which| document.design.view.ruled.get(which));
        if let Some(ruled) = over {
            let shift = ui.input(|input| input.modifiers.shift);
            ui.ctx().set_cursor_icon(pointer(*ruled, shift));
        }
    }

    /// A guide drawn out of the ruler a place of the screen is on: a
    /// level one out of the top ruler, an upright one out of the left.
    /// None, off the rulers, or in the corner where they meet; and so
    /// with the rulers hidden, when the cloth has all the room.
    fn out_of_a_ruler(&self, at: Pos2, whole: Rect) -> Option<Held> {
        let (above, beside) = (at.y < self.view.top(), at.x < self.view.left());
        if !whole.contains(at) || above == beside {
            return None;
        }
        let p = self.place(at);
        Some(Held {
            ruled: Ruled::straight(beside, if beside { p.x } else { p.y }),
            which: None,
            off: true,
            turning: false,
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
        let (p, near) = (self.place(at), self.mm(NEAR));
        (document.design.view.ruled.iter().enumerate())
            .map(|(which, ruled)| (which, ruled.distance(p)))
            .filter(|(_, off)| *off <= near)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(which, _)| which)
    }

    /// The guide held goes where the pointer is (to a hundredth of a
    /// millimetre), that place the one it's turned about from then on;
    /// or, taken to be turned, it turns about the place it has, to go
    /// through where the pointer is.
    fn rule_to(&mut self, at: Pos2) {
        let (p, on) = (self.place(at), self.view.contains(at));
        let Some(held) = &mut self.ruled.held else {
            return;
        };
        if held.turning {
            let from = p - held.ruled.through();
            if from.x.hypot(from.y) >= TOO_NEAR {
                let level = from.y.atan2(from.x).to_degrees();
                held.ruled.turn = kept(if held.ruled.upright { level - 90.0 } else { level });
            }
            return;
        }
        let hundredth = |v: f64| (v * 100.0).round() / 100.0;
        (held.ruled.at, held.ruled.about) = match held.ruled.upright {
            true => (hundredth(p.x), hundredth(p.y)),
            false => (hundredth(p.y), hundredth(p.x)),
        };
        held.off = !on;
    }

    /// The guide held is let go: over the cloth it's put there; over a
    /// ruler, it's gone.
    fn let_go_of_ruled(&mut self, document: &mut Document) {
        let Some(held) = self.ruled.held.take() else {
            return;
        };
        match (held.which, held.off) {
            (None, false) => document.rule(held.ruled),
            (Some(which), false) => document.rule_again(which, held.ruled),
            (Some(which), true) => document.unrule(which),
            (None, true) => {}
        }
    }

    /// The guides, across all of the cloth's room, and the one held as
    /// the pointer has it: with how far along the ruler that is, or,
    /// being turned, how far it's turned. One that's turned has a dot
    /// at the place it's turned about.
    pub(crate) fn ruled_lines(&self, painter: &Painter, document: &Document, colors: &Palette, unit: Unit) {
        if !self.ruled.shown {
            return;
        }
        let line = Stroke::new(1.0, GUIDE);
        // (Further than the room's corners are from the place it goes
        // through, each way.)
        let across = self.mm(self.view.size().length());
        let draw = |ruled: Ruled, dotted: bool| {
            let on = self.spot(ruled.through());
            match (ruled.is_straight(), ruled.upright) {
                (true, true) => painter.vline(on.x.round() + 0.5, self.view.y_range(), line),
                (true, false) => painter.hline(self.view.x_range(), on.y.round() + 0.5, line),
                (false, _) => {
                    let far = across + ruled.through().distance(self.place(self.view.center()));
                    let (from, to) = (ruled.through() - ruled.way() * far, ruled.through() + ruled.way() * far);
                    painter.line_segment([self.spot(from), self.spot(to)], line)
                }
            };
            if dotted || !ruled.is_straight() {
                painter.circle_filled(on, 3.0, GUIDE);
            }
        };
        for ruled in self.ruled.lying(document) {
            draw(ruled, false);
        }
        let Some(held) = self.ruled.held.filter(|held| !held.off) else {
            return;
        };
        draw(held.ruled, held.turning);
        let on = self.spot(held.ruled.through());
        let along = || words().figure(unit.of(held.ruled.at), unit.places());
        let (said, corner) = match (held.turning, held.ruled.is_straight(), held.ruled.upright) {
            // How far it's turned, by the place it's turned about.
            (true, _, _) => (
                format!("{}°", words().figure(held.ruled.turn, 0)),
                on + egui::vec2(10.0, 10.0),
            ),
            // How far along the ruler, beside the ruler it's read on.
            (false, true, true) => (along(), pos2(on.x + 6.0, self.view.top() + 6.0)),
            (false, true, false) => (along(), pos2(self.view.left() + 6.0, on.y - 22.0)),
            (false, false, _) => return,
        };
        let galley = painter.layout_no_wrap(said, theme::font(10.0, MEDIUM), colors.text);
        let tag = Rect::from_min_size(corner, galley.size()).expand2(egui::vec2(5.0, 2.0));
        painter.rect_filled(tag, 4.0, colors.ruler);
        painter.galley(corner, galley, colors.text);
    }
}

/// The pointer for a guide: across a level one and up and down an
/// upright one, the way it's taken; over one that's turned, the one
/// that moves; and to turn one, the cross.
fn pointer(ruled: Ruled, turning: bool) -> CursorIcon {
    match (turning, ruled.is_straight(), ruled.upright) {
        (true, _, _) => CursorIcon::Crosshair,
        (false, false, _) => CursorIcon::Move,
        (false, true, true) => CursorIcon::ResizeHorizontal,
        (false, true, false) => CursorIcon::ResizeVertical,
    }
}
