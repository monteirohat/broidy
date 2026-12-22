//! The teacher: what plays a lesson in the app's own window.
//!
//! A lesson's steps ([`crate::lesson`]) are carried out by a pointer of
//! the teacher's own, whose moves, presses, keys and typed words are
//! put into the window's own input, where a mouse's and a keyboard's
//! come in ([`Hooks`]): the tools, the panels and the cloth answer them
//! as they answer a hand. Nothing is sent to the system, and nothing is
//! asked of it. The controls are found as a screen reader finds them,
//! from what the window says of itself as it's drawn ([`Node`]).
//!
//! Here: the wire between the window's input and the teacher, the
//! controls as they're read and looked up, how the pointer moves, what
//! of a lesson is drawn over the window, and the lesson's bar. What
//! carries the steps out on the app is the app's own
//! (`app/teaching.rs`).

use crate::icons::Icon;
use crate::lesson::{Held, Kind, Step, plain};
use crate::theme::{self, BOLD, MEDIUM};
use crate::tools::Tool;
use crate::widgets;
use crate::words::words;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Event, Layout, Modifiers, PointerButton, Pos2, Rect, Sense, Stroke,
    Vec2, accesskit, pos2, vec2,
};
use std::cell::Cell;
use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

/// The teacher's blue: its pointer, its rings and what it outlines.
pub const BLUE: Color32 = Color32::from_rgb(40, 140, 255);
/// A note's ground: a deeper blue than the pointer.
const NOTE: Color32 = Color32::from_rgb(22, 96, 200);

/// The speeds a lesson is shown at: each press of the bar's button
/// goes to the next, and round again.
pub const SPEEDS: [f32; 7] = [0.5, 0.75, 1.0, 1.5, 2.0, 4.0, 8.0];

/// How many times the pace a step is finished at, once Next asks for
/// the one after it.
pub const HURRY: f32 = 12.0;

/// How long a control is looked for, by the lesson's clock, before the
/// step is given up.
pub const PATIENCE: f32 = 2.5;

/// How fast the teacher's wheel is turned to bring a control into view,
/// points a second of the lesson's clock; and the most of it handed to
/// the window at a time. A turn of 8 points or more a window takes a
/// part of at each frame that follows, so that it runs on after the
/// wheel has stopped; a smaller one is taken whole, at once.
pub const WHEEL: f32 = 600.0;
pub const NOTCH: f32 = 6.0;

/// A turn of the teacher's wheel: where the control it's bringing into
/// view was then, how long the wheel had been at it, and whether what
/// the turn did has been seen. (A list takes a turn at the frame after
/// it's handed over and is drawn where that put it at the frame after
/// that: one frame more than anything else the teacher's hand does.)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turned {
    pub was: f32,
    pub since: f32,
    pub seen: bool,
}

/// The speed there is nearest to one asked for.
pub fn snapped(speed: f32) -> f32 {
    let nearer = |a: &f32, b: &f32| (a - speed).abs().total_cmp(&(b - speed).abs());
    SPEEDS.into_iter().min_by(nearer).unwrap_or(1.0)
}

/// The speed after this one.
pub fn next_speed(speed: f32) -> f32 {
    let at = SPEEDS.iter().position(|there| *there == snapped(speed)).unwrap_or(2);
    SPEEDS[(at + 1) % SPEEDS.len()]
}

/// How a speed is written: "1×", "0.75×".
pub fn speed_said(speed: f32) -> String {
    format!("{speed}×")
}

/// How long the pointer takes to cross so many points, seconds: longer
/// the further, and never more than 2.2.
pub fn travel(points: f32) -> f32 {
    (0.32 + 0.21 * (1.0 + points / 36.0).log2()).min(2.2)
}

/// And with the button held: half as long again and a little more.
pub fn travel_dragging(points: f32) -> f32 {
    (travel(points) * 1.5 + 0.2).min(2.2)
}

/// How far along its way the pointer is, `share` of its time gone: off
/// slowly, fastest in the middle, slowing onto what it's going to.
pub fn eased(share: f32) -> f32 {
    let t = share.clamp(0.0, 1.0);
    t * t * t * (10.0 - 15.0 * t + 6.0 * t * t)
}

/// Where the pointer is, so far along its way from one place to
/// another: bowed a little to one side, by the smaller of 11% of the
/// way and 46 points at its middle; straight where it's `straight` (a
/// drag) or the way is under 24 points.
pub fn along(from: Pos2, to: Pos2, share: f32, straight: bool) -> Pos2 {
    let (way, far) = (to - from, from.distance(to));
    let on = from + way * share;
    if straight || far < 24.0 {
        return on;
    }
    let bow = (0.11 * far).min(46.0);
    let aside = vec2(-way.y, way.x) / far;
    on + aside * bow * (std::f32::consts::PI * share).sin()
}

/// How long a note is left up to be read, seconds.
pub fn reading(note: &str, titled: bool) -> f32 {
    (1.2 + 0.045 * note.chars().count() as f32).min(9.0) + if titled { 0.8 } else { 0.0 }
}

/// Whoever waits to be told how a lesson went: where what's said goes,
/// and where a picture of the design goes with it.
#[derive(Clone)]
pub struct Caller {
    answer: Sender<Answer>,
    picture: Pictured,
    /// What's said after whatever it's told went well: what's left of
    /// a picture's plan, say.
    note: Option<Arc<str>>,
    /// Whether it still waits: answered, or let go by whoever held it
    /// for it, it's told nothing more.
    waits: Waits,
}

/// How a caller stands, for the two that can end its wait to agree on
/// which did: the app, which answers it, and the server, which lets it
/// go when its lesson outlasts what a call is held ([`Caller::waits`]).
#[derive(Clone, Default)]
pub struct Waits(Arc<std::sync::atomic::AtomicU8>);

impl Waits {
    const WAITING: u8 = 0;
    const ANSWERED: u8 = 1;
    const LET_GO: u8 = 2;

    fn ends(&self, how: u8) -> bool {
        use std::sync::atomic::Ordering::SeqCst;
        (self.0).compare_exchange(Waits::WAITING, how, SeqCst, SeqCst).is_ok()
    }

    /// Lets the caller go, told something else than how its lesson
    /// went. False: it has been answered, and that answer is its.
    pub fn let_go(&self) -> bool {
        self.ends(Waits::LET_GO)
    }
}

/// The picture that goes with an answer, where there's one: a PNG.
pub type Pictured = Arc<Mutex<Option<Vec<u8>>>>;

impl Caller {
    /// A caller, with where its answer and its picture are read.
    pub fn new() -> (Caller, Receiver<Answer>, Pictured) {
        let (answer, answered) = channel();
        let picture = Pictured::default();
        let caller = Caller {
            answer,
            picture: picture.clone(),
            note: None,
            waits: Waits::default(),
        };
        (caller, answered, picture)
    }

    /// Answers. An error: nobody waits for it any more (it was answered
    /// already, let go, or gone), so whoever it was hasn't heard this.
    pub fn send(&self, answer: Answer) -> Result<(), std::sync::mpsc::SendError<Answer>> {
        let answer = match (answer, &self.note) {
            (Ok(said), Some(note)) => Ok(format!("{said} {note}")),
            (answer, _) => answer,
        };
        if !self.waits.ends(Waits::ANSWERED) {
            return Err(std::sync::mpsc::SendError(answer));
        }
        self.answer.send(answer)
    }

    /// How it stands, for whoever holds it to let it go.
    pub fn waits(&self) -> Waits {
        self.waits.clone()
    }

    /// The same caller, told this too after whatever went well.
    pub fn noted(mut self, note: &str) -> Caller {
        let note = match &self.note {
            Some(had) => format!("{had} {note}"),
            None => note.to_string(),
        };
        self.note = (!note.trim().is_empty()).then(|| Arc::from(note.trim()));
        self
    }

    /// Puts a picture with the answer to come.
    pub fn picture(&self, png: Vec<u8>) {
        *held(&self.picture) = Some(png);
    }
}

thread_local! {
    /// Whether the teacher has this thread's window: what would reach
    /// outside the design asks, and does nothing while it has.
    static ACTING: Cell<bool> = const { Cell::new(false) };
}

/// Whether the teacher has the window, on the thread the window is
/// drawn on.
pub fn acting() -> bool {
    ACTING.with(Cell::get)
}

pub(crate) fn set_acting(acting: bool) {
    ACTING.with(|flag| flag.set(acting));
}

// --- the window's parts ------------------------------------------------------------------

/// A part of the window, for a control to be looked for in and for
/// what a lesson may press to be told by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    /// The menus along the window's top.
    Menus,
    /// The bar under them: the designs, files, sending, the update.
    Bar,
    Tools,
    Panel(crate::panels::Panel),
    /// What a panel shows under its head: no more of it is seen than
    /// is here.
    PanelBody(crate::panels::Panel),
    /// What a panel lists, between its head and its foot: no more of
    /// it is seen than is here.
    List,
    Foot,
    /// The threads to choose from, while they're open: what's seen of
    /// their list, which scrolls; and the field a maker's chart is
    /// searched in.
    Threads,
    ThreadSearch,
}

/// A part of the window as it was drawn: where, and the Ui it's drawn
/// in (0 where that isn't said), which what's in it is told by.
pub(crate) type Mark = (Region, Rect, u64);

#[derive(Clone, Default)]
struct Marks(Vec<Mark>);

fn marks_id() -> egui::Id {
    egui::Id::unique("the teacher's marks")
}

/// Says where a part of the window is, as it's drawn.
pub fn mark(ctx: &egui::Context, region: Region, rect: Rect) {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Marks>(marks_id())
            .0
            .push((region, rect, 0))
    });
}

/// Says where a part of the window is, and which Ui it's drawn in:
/// what's drawn in that, and falls outside the part, is out of sight.
pub fn mark_ui(ui: &egui::Ui, region: Region, rect: Rect) {
    let within = ui.unique_id().value();
    (ui.ctx()).data_mut(|data| {
        data.get_temp_mut_or_default::<Marks>(marks_id())
            .0
            .push((region, rect, within))
    });
}

/// The parts drawn since they were last taken.
pub(crate) fn marks_taken(ctx: &egui::Context) -> Vec<Mark> {
    ctx.data_mut(|data| std::mem::take(&mut data.get_temp_mut_or_default::<Marks>(marks_id()).0))
}

// --- the wire ----------------------------------------------------------------------------

/// A control, as the window says it is.
#[derive(Clone, Debug)]
pub struct Node {
    pub id: u64,
    pub kind: Option<Kind>,
    pub name: String,
    pub value: String,
    pub rect: Rect,
    pub disabled: bool,
    /// On, or chosen, where it's something that is.
    pub on: Option<bool>,
    /// What it's in, the nearest first.
    pub within: Vec<u64>,
    /// It takes words: a field.
    pub field: bool,
    /// What it goes from and to, where it's set along a range and says
    /// so: a slider read evenly from one end to the other.
    pub range: Option<(f64, f64)>,
}

/// What the window's input and the teacher both have.
#[derive(Default)]
pub struct Wire {
    /// The window is the teacher's: the person's input is set aside.
    pub taken: bool,
    /// The teacher's own input, for the next frame.
    pub events: Vec<Event>,
    /// What the teacher holds.
    pub held: Modifiers,
    /// Where the teacher's pointer is.
    pub at: Pos2,
    /// The teacher's own button is down.
    pub down: bool,
    /// The lesson's bar: a press of the person's there is theirs.
    pub bar: Option<Rect>,
    /// Update, at the foot of the person's own half in Split: a press of
    /// theirs on it is theirs too.
    pub update: Option<u64>,
    /// The button of the bar a press of theirs went down on.
    theirs: Option<u64>,
    /// The window was the teacher's at the last frame.
    was_taken: bool,
    /// Escape was pressed while the window was the teacher's.
    pub escaped: bool,
    /// The bar's field for a question has the keys: what the person
    /// types is theirs, for as long.
    pub typing: bool,
    /// Where the person's own pointer is.
    pub person: Option<Pos2>,
    /// The controls as they were last drawn: none, where the window
    /// didn't say what's in it.
    pub nodes: Vec<Node>,
    /// How many times the window has been drawn.
    pub drawn: u64,
}

/// What's hooked into the window's input and output.
struct Hooks(Arc<Mutex<Wire>>);

fn held<T>(lock: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl egui::Plugin for Hooks {
    fn debug_name(&self) -> &'static str {
        "teacher"
    }

    fn input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        let mut wire = held(&self.0);
        if !wire.taken {
            wire.theirs = None;
            for event in &input.events {
                match event {
                    Event::PointerMoved(at) => wire.person = Some(*at),
                    Event::PointerGone => wire.person = None,
                    _ => {}
                }
            }
            // (What the teacher still had to hand over as the window
            // was given back, its button let go; and nothing held.)
            if std::mem::take(&mut wire.was_taken) || !wire.events.is_empty() {
                let mut events = std::mem::take(&mut wire.events);
                events.push(Event::ModifiersChanged(Modifiers::NONE));
                events.append(&mut input.events);
                input.events = events;
            }
            return;
        }
        wire.was_taken = true;
        // The teacher's hand is its own: what it types is taken whether
        // or not the window has the keys just now (the person may have
        // gone to another program while the lesson plays), where a
        // field takes what's typed only in a window that has them.
        input.focused = true;
        if let Some(viewport) = input.viewports.get_mut(&input.viewport_id) {
            viewport.focused = Some(true);
        }
        // The person's: set aside, but Escape, which is noted, and a
        // press on a button of the lesson's bar. The pointer the window
        // knows is the teacher's, which may be in the middle of a drag:
        // so their press there isn't handed on as a press, but as the
        // button asked for by name, the way what reads the screen for
        // someone presses one.
        let bar = bar_id().value();
        let on_bar = |wire: &Wire, at: Pos2| wire.bar.is_some_and(|bar| bar.contains(at));
        let button_at = |wire: &Wire, at: Pos2| {
            (wire.nodes.iter())
                .filter(|node| node.kind == Some(Kind::Button) && !node.disabled && node.rect.contains(at))
                .filter(|node| on_bar(wire, at) && node.within.contains(&bar) || wire.update == Some(node.id))
                .min_by(|a, b| a.rect.area().total_cmp(&b.rect.area()))
                .map(|node| node.id)
        };
        let mut theirs = Vec::new();
        let typing = wire.typing;
        for event in input.events.drain(..) {
            match &event {
                // (What they write in the bar's field, and the keys that
                // go with writing: Escape there puts the field away. No
                // command's keys.)
                Event::Text(_) | Event::Paste(_) if typing => theirs.push(event),
                Event::Key { modifiers, .. }
                    if typing && !modifiers.command && !modifiers.ctrl && !modifiers.mac_cmd && !modifiers.alt =>
                {
                    theirs.push(event);
                }
                Event::Key {
                    key: egui::Key::Escape,
                    pressed: true,
                    ..
                } => wire.escaped = true,
                Event::PointerMoved(at) => wire.person = Some(*at),
                Event::PointerGone => wire.person = None,
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    ..
                } => {
                    wire.person = Some(*pos);
                    if *pressed {
                        wire.theirs = button_at(&wire, *pos);
                    } else if let Some(button) = wire.theirs.take()
                        && button_at(&wire, *pos) == Some(button)
                    {
                        theirs.push(Event::AccessKitActionRequest(accesskit::ActionRequest {
                            action: accesskit::Action::Click,
                            target_tree: accesskit::TreeId::ROOT,
                            target_node: accesskit::NodeId(button),
                            data: None,
                        }));
                    }
                }
                // (What reads the screen for someone presses the bar's
                // buttons its own way.)
                Event::AccessKitActionRequest(request) => {
                    let target = request.target_node.0;
                    let there = wire.nodes.iter().find(|node| node.id == target);
                    if there.is_some_and(|node| node.within.contains(&bar)) || wire.update == Some(target) {
                        theirs.push(event);
                    }
                }
                _ => {}
            }
        }
        input.dropped_files.clear();
        input.hovered_files.clear();
        let mut events = vec![Event::ModifiersChanged(wire.held)];
        events.append(&mut wire.events);
        events.extend(theirs);
        input.events = events;
    }

    fn output_hook(&mut self, _ctx: &egui::Context, output: &mut egui::FullOutput) {
        let mut wire = held(&self.0);
        wire.drawn += 1;
        match &output.platform_output.accesskit_update {
            Some(update) => wire.nodes = read(update),
            None => wire.nodes.clear(),
        }
        if wire.taken {
            // Nothing leaves the window by the teacher's hand: no
            // address opened, nothing put on the clipboard.
            output.platform_output.commands.clear();
        }
    }
}

/// What kind of control a node of the window's is, where it's one a
/// lesson can name.
fn kind_of(role: accesskit::Role) -> Option<Kind> {
    use accesskit::Role;
    Some(match role {
        Role::Button
        | Role::DefaultButton
        | Role::ComboBox
        | Role::RadioButton
        | Role::Link
        | Role::ColorWell
        | Role::DisclosureTriangle => Kind::Button,
        Role::MenuItem | Role::MenuItemCheckBox | Role::MenuItemRadio => Kind::MenuItem,
        Role::CheckBox | Role::Switch => Kind::Checkbox,
        Role::TextInput | Role::MultilineTextInput | Role::SpinButton | Role::NumberInput | Role::SearchInput => {
            Kind::Field
        }
        Role::Slider => Kind::Slider,
        Role::Tab => Kind::Tab,
        Role::Row | Role::ListItem | Role::TreeItem | Role::Cell => Kind::Row,
        Role::Label | Role::Paragraph | Role::Heading => Kind::Text,
        _ => return None,
    })
}

fn read(update: &accesskit::TreeUpdate) -> Vec<Node> {
    let mut inside: HashMap<u64, u64> = HashMap::new();
    for (id, node) in &update.nodes {
        for child in node.children() {
            inside.insert(child.0, id.0);
        }
    }
    let mut nodes = Vec::new();
    for (id, node) in &update.nodes {
        let Some(bounds) = node.bounds() else {
            continue;
        };
        let rect = Rect::from_min_max(
            pos2(bounds.x0 as f32, bounds.y0 as f32),
            pos2(bounds.x1 as f32, bounds.y1 as f32),
        );
        let kind = kind_of(node.role());
        let value = match (node.value(), node.numeric_value()) {
            (Some(value), _) => value.to_string(),
            (None, Some(number)) => format!("{}", (number * 1000.0).round() / 1000.0),
            (None, None) => String::new(),
        };
        // (What's only words says them as its value.)
        let (name, value) = match (node.label(), kind) {
            (Some(label), _) => (label.to_string(), value),
            (None, Some(Kind::Text)) => (value, String::new()),
            (None, _) => (String::new(), value),
        };
        let mut within = Vec::new();
        let mut at = id.0;
        while let Some(parent) = inside.get(&at) {
            within.push(*parent);
            at = *parent;
        }
        let on = match node.toggled() {
            Some(toggled) => Some(toggled == accesskit::Toggled::True),
            None => node.is_selected(),
        };
        nodes.push(Node {
            id: id.0,
            kind,
            name,
            value,
            rect,
            disabled: node.is_disabled(),
            on,
            within,
            field: matches!(
                node.role(),
                accesskit::Role::TextInput | accesskit::Role::MultilineTextInput | accesskit::Role::SearchInput
            ),
            range: node.min_numeric_value().zip(node.max_numeric_value()),
        });
    }
    // (As they're read: down the window, and across it.)
    nodes.sort_by(|a, b| {
        let (a, b) = (a.rect.left_top(), b.rect.left_top());
        (a.y.round(), a.x.round())
            .partial_cmp(&(b.y.round(), b.x.round()))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    nodes
}

/// Whether a control goes by a name: by the name itself, or by one
/// that goes on with a colon or a bracketed part after it ("Red" for
/// "Red (800)"): `exactly` says which.
pub fn goes_by(name: &str, asked: &str) -> Option<bool> {
    let (name, asked) = (plain(name), plain(asked));
    if name.is_empty() || asked.is_empty() {
        return None;
    }
    if name == asked {
        return Some(true);
    }
    let rest = name.strip_prefix(&asked)?;
    (rest.starts_with(':') || rest.starts_with(" (")).then_some(false)
}

/// Whether a control of one kind is what's asked for as another: most
/// of what's pressed here says it's a button.
fn is_a(node: Kind, asked: Kind) -> bool {
    node == asked
        || matches!(
            (node, asked),
            (
                Kind::Button | Kind::MenuItem,
                Kind::Button | Kind::MenuItem | Kind::Tab | Kind::Row | Kind::Checkbox
            ) | (Kind::Checkbox, Kind::Button)
        )
}

/// What was looked for and wasn't there.
#[derive(Debug, Default)]
pub struct Missing {
    /// It's there, as another kind.
    pub as_kind: Option<Kind>,
    /// It's there, and can't be pressed now.
    pub greyed: bool,
    /// The names nearest it, the nearest first: [`NEAR`] at most.
    pub near: Vec<String>,
    /// What there is, [`THERE`] names at most, and how many more; with
    /// a menu or a list open, what's in that (`open`).
    pub there: Vec<String>,
    pub more: usize,
    pub open: bool,
}

/// What's drawn in the lesson's own bar has this among what it's in.
pub(crate) fn bar_id() -> egui::Id {
    egui::Id::unique("the lesson's bar")
}

/// A control looked for.
pub struct Sought<'a> {
    pub name: &'a str,
    pub kind: Option<Kind>,
    /// Other names it may go by: a menu's row is called by its name
    /// and its keys.
    pub also: &'a [String],
    /// The part of the window it's in, where that's said.
    pub within: Option<Rect>,
    /// The Ui it's drawn in, where that's said.
    pub owner: Option<u64>,
    /// What it isn't drawn in.
    pub outside: &'a [u64],
}

/// Finds a control among those drawn: `covered` says whether something
/// is over a control, `popup` whether it's in a menu or a list that's
/// open. Where several go by the name, the row of an open menu comes
/// first, then a button, a checkbox, a tab or a row, then a field,
/// then words, and a slider only where one is asked for; one that can
/// be pressed before one that can't, one in the open before one that's
/// covered.
pub fn find<'a>(
    nodes: &'a [Node],
    sought: &Sought<'_>,
    covered: &dyn Fn(&Node) -> bool,
    popup: &dyn Fn(&Node) -> bool,
) -> Result<&'a Node, Missing> {
    let here = |node: &&Node| {
        node.kind.is_some()
            && node.rect.is_positive()
            && sought.within.is_none_or(|within| within.contains(node.rect.center()))
            && sought.owner.is_none_or(|owner| node.within.contains(&owner))
            && !sought.outside.iter().any(|outside| node.within.contains(outside))
    };
    let there: Vec<&Node> = nodes.iter().filter(here).collect();
    let named: Vec<(&Node, bool)> = (there.iter())
        .filter_map(|node| {
            let also = || sought.also.iter().any(|also| plain(also) == plain(&node.name));
            goes_by(&node.name, sought.name)
                .or_else(|| also().then_some(true))
                .map(|exactly| (*node, exactly))
        })
        .collect();
    let mut fits: Vec<(&Node, bool)> = (named.iter().copied())
        .filter(|(node, _)| match (sought.kind, node.kind) {
            (Some(asked), Some(kind)) => is_a(kind, asked),
            (None, Some(kind)) => kind != Kind::Slider,
            (_, None) => false,
        })
        .collect();
    // A number's box goes by its row's name: the field beside the words.
    if fits.is_empty() && sought.kind == Some(Kind::Field) {
        let rows = named.iter().filter(|(node, _)| node.kind == Some(Kind::Text));
        for (row, exactly) in rows {
            let beside = (there.iter())
                .filter(|node| node.kind == Some(Kind::Field))
                .filter(|node| (node.rect.center().y - row.rect.center().y).abs() < 14.0)
                .filter(|node| node.rect.center().x > row.rect.left())
                .min_by(|a, b| a.rect.left().total_cmp(&b.rect.left()));
            fits.extend(beside.map(|field| (*field, *exactly)));
        }
    }
    let rank = |(node, exactly): &(&Node, bool)| {
        let kind = match node.kind {
            _ if popup(node) => 0,
            Some(Kind::Button | Kind::Checkbox | Kind::Tab | Kind::Row | Kind::MenuItem) => 1,
            Some(Kind::Field) => 2,
            Some(Kind::Text) => 3,
            _ => 4,
        };
        kind + if *exactly { 0 } else { 5 } + if node.disabled { 10 } else { 0 } + if covered(node) { 20 } else { 0 }
    };
    if let Some((found, _)) = fits.iter().min_by_key(|fit| rank(fit)) {
        return Ok(found);
    }
    let mut missing = Missing {
        as_kind: named.first().and_then(|(node, _)| node.kind),
        ..Missing::default()
    };
    let asked = plain(sought.name);
    let named_there = |only_open: bool| {
        let mut names: Vec<String> = Vec::new();
        for node in (there.iter()).filter(|node| !only_open || popup(node)) {
            let name = node.name.trim();
            if !name.is_empty() && node.kind != Some(Kind::Text) && !names.iter().any(|had| had == name) {
                names.push(name.to_string());
            }
        }
        names
    };
    // The names nearest what was asked for, the nearest first: among
    // everything there, whatever is open.
    let everything = named_there(false);
    let mut near: Vec<(usize, &String)> = (everything.iter())
        .map(|name| (nearness(&plain(name), &asked), name))
        .filter(|(near, _)| *near > 0)
        .collect();
    near.sort_by_key(|(near, _)| std::cmp::Reverse(*near));
    missing.near = near.into_iter().take(NEAR).map(|(_, name)| name.clone()).collect();
    // What's there, in few names: with a menu or a list open, what's
    // open, which is all that can be pressed.
    let mut names = match there.iter().any(|node| popup(node)) {
        true => {
            missing.open = true;
            named_there(true)
        }
        false => everything,
    };
    missing.more = names.len().saturating_sub(THERE);
    names.truncate(THERE);
    missing.there = names;
    Err(missing)
}

/// How many of the nearest names, and of the names there are, an agent
/// is told where a control isn't found: few, for the answer to cost
/// little to read. (The `screen` topic of the guide has them all.)
pub const NEAR: usize = 8;
pub const THERE: usize = 24;
/// And how many letters of the names there are, past the first four.
pub const LETTERS: usize = 400;

/// How near a name is to the one asked for, both plain: 0 where it has
/// nothing of it. One that has the other whole in it comes first, then
/// by the words they share, then by how they begin.
fn nearness(name: &str, asked: &str) -> usize {
    if name.is_empty() || asked.is_empty() {
        return 0;
    }
    let words = |text: &str| -> Vec<String> {
        text.split(|letter: char| !letter.is_alphanumeric())
            .filter(|word| word.chars().count() >= 3)
            .map(str::to_string)
            .collect()
    };
    let whole = name.contains(asked) || (name.chars().count() >= 3 && asked.contains(name));
    let (ours, theirs) = (words(name), words(asked));
    let shared = ours.iter().filter(|word| theirs.contains(word)).count();
    let begun = (name.chars().zip(asked.chars()))
        .take_while(|(one, other)| one == other)
        .count();
    usize::from(whole) * 1000 + shared * 10 + if begun >= 4 { begun.min(9) } else { 0 }
}

// --- a lesson, as it stands ----------------------------------------------------------------

/// How a lesson stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// A step is being shown, or the next is about to be: the window
    /// is the teacher's.
    Showing,
    /// Stopped in the middle of a step, as it is: the window is the
    /// teacher's still.
    Paused,
    /// Between steps, until it's asked to go on: the window is the
    /// person's.
    Waiting,
    /// At a step that couldn't be shown.
    Stopped,
    /// Every step it has was shown.
    Done,
}

/// A lesson, as a test (or anything outside) may know it.
#[derive(Clone, Debug)]
pub struct Standing {
    /// The step on the bar: the one being shown, or the last shown. 0
    /// before the first.
    pub step: usize,
    pub steps: usize,
    pub state: State,
    /// More steps are on their way.
    pub more: bool,
    /// Where the teacher's pointer is.
    pub pointer: Pos2,
    /// The teacher's button is down.
    pub pressing: bool,
    /// The window is the teacher's.
    pub acting: bool,
    pub collapsed: bool,
    /// What the teacher is at, outlined: a control of the window's.
    pub outlined: Option<Rect>,
    /// The note that's up.
    pub note: Option<String>,
    /// Why it stopped, where a step couldn't be shown: as its agent is told.
    pub stopped: Option<String>,
}

/// What a call is answered with.
pub type Answer = Result<String, String>;

/// Something the teacher does: what a step's actions are made of, one
/// thing at a time.
#[derive(Clone, Debug)]
pub(crate) enum Op {
    /// The step's action so many along begins: what it's made of is
    /// worked out as the window is then.
    Act(usize),
    Wait(f32),
    /// Waits, by the window's own clock, until a click where the
    /// pointer is wouldn't be taken with the one before it for one
    /// place clicked twice.
    Apart,
    /// Waits as long as the note that's up takes to read, then takes
    /// it down (unless the lesson is taken a step at a time and this
    /// is the step's last).
    Read {
        last: bool,
    },
    /// What a place needs before the pointer sets off for it: its
    /// panel in view, the control scrolled to, the spot on the screen.
    Reach(Aim, u8),
    /// The pointer goes there.
    Go {
        to: Aim,
        dragging: bool,
    },
    Press(PointerButton),
    Release(PointerButton),
    /// A click begins, or is over: it isn't stopped half way (held
    /// too long, it would be no click).
    Clicking(bool),
    Hold(Held),
    LetGo,
    Tap(egui::Key, Modifiers),
    /// Chooses everything in the field that has the keys, if one has.
    SelectAll,
    Text(String),
    Run(crate::app::Command, Option<std::path::PathBuf>),
    Note {
        title: Option<String>,
        text: String,
    },
    Unnote,
    /// The view drawn in or out, a little a frame, until so many
    /// points go to a millimetre.
    Zoom {
        scale: f32,
        since: f32,
    },
    /// The view slid by so many points, over a moment.
    Slide {
        by: Vec2,
        left: f32,
    },
    /// The cloth's places, all to be in view and clear before a press.
    Clear(Vec<Aim>),
    /// The wheel turned over where the pointer is until a control is in
    /// the middle of what its panel shows, or as near it as the panel
    /// scrolls: for how long now, and the wheel's last turn.
    Scroll {
        to: Aim,
        since: f32,
        turned: Option<Turned>,
    },
    /// The file Import takes in place of the system's dialog.
    File(Option<std::path::PathBuf>),
    /// Fails unless it's so.
    Check(Check),
    /// A tool taken as its key takes it.
    Take(Tool),
    /// A thread chosen among the threads, as a hand does it: see
    /// [`Seek`].
    Thread(Box<Seek>),
    /// Things put back as they were before the step, and then.
    Restore(Then),
}

/// A thread being chosen: the threads are opened from their button,
/// the thread brought into sight where it isn't (a maker's chart
/// searched for its number, the list wheeled), and clicked where it is.
#[derive(Clone, Debug)]
pub(crate) struct Seek {
    pub thread: crate::threads::Thread,
    /// The note the step gives it, under the thread's name.
    pub tip: Option<String>,
    /// How many times the threads were opened for it.
    pub opened: u8,
    /// Its number was typed in the chart's search.
    pub searched: bool,
    /// How many times the wheel was turned for it.
    pub turns: u16,
    /// How many drawings running it wasn't in sight.
    pub missed: u8,
    /// Where it was seen at the last drawing: it's gone to once it's
    /// still (a list just wheeled is on the move for a moment).
    pub seen: Option<Pos2>,
}

/// What becomes of the lesson once things are as they were before a
/// step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Then {
    /// It waits to be asked to go on.
    Wait,
    /// It plays again from its first step.
    Begin,
    /// It's stopped at the step that couldn't be shown.
    Stop,
    /// It plays from the step after so many: the lesson was changed
    /// from there on.
    At(usize),
    /// Split is put on, or off, and the step is shown again from its
    /// start on the side the lesson is on then.
    Split,
}

/// What a step looks at once it has done something, before it's said to
/// be shown: whether what it did took. Only what can be known cheaply,
/// from the design and from what the window says is in it; where it
/// can't be known, nothing is looked at.
#[derive(Clone, Debug)]
pub(crate) enum Check {
    InHand(Tool),
    /// The thread is the one sewn with now, and the threads are closed.
    Threaded(crate::threads::Thread),
    /// What was typed is what the field that has the keys holds.
    Typed(String),
    /// A field typed into, with Enter pressed after, hasn't gone back to
    /// what it held with the design as it was: which field, what it
    /// held, what was typed, how many changes the design had had, and
    /// how many drawings of the window it's looked at after.
    Entered {
        field: u64,
        held: String,
        typed: String,
        changes: u64,
        frames: u8,
    },
    /// A drag over the cloth with a tool that draws left something
    /// drawn: how many objects there were, and how many changes the
    /// design had had.
    Drew {
        tool: Tool,
        objects: usize,
        changes: u64,
    },
    /// A click, a drag or Enter with a tool that places points: a line
    /// is being placed still, or there's one more object than there was.
    Placed {
        tool: Tool,
        objects: usize,
    },
    /// A click with the Border tool made a border: one more object.
    Bordered {
        objects: usize,
    },
    /// A click on an object, or on its row among the layers, picked it.
    Picked(broidy_engine::model::ObjectId),
    /// Whether the control about to be pressed is a kind's tile of the
    /// Stitch panel that isn't lit, noted for [`Check::Sewn`]. (Never
    /// fails.)
    Tile(Aim),
    /// What's picked is sewn as the tile pressed says.
    Sewn,
}

/// Where the pointer is to go.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Aim {
    Control {
        name: String,
        panel: Option<crate::panels::Panel>,
        kind: Option<Kind>,
        /// Only a row of a menu or a list that's open.
        offered: bool,
        /// Only in this part of the window.
        region: Option<Region>,
        /// How far across and down it: its middle, where not said.
        at: Option<(f64, f64)>,
    },
    Object {
        which: crate::lesson::Which,
        at: Option<(f64, f64)>,
    },
    Mm(f64, f64),
    PanelHead(crate::panels::Panel),
    /// The middle of what a panel shows: where the wheel scrolls it.
    PanelMiddle(crate::panels::Panel),
    /// The middle of a part of the window.
    Middle(Region),
    /// Just inside a menu that's open beside the pointer, at the
    /// pointer's own height: the way into it.
    Across(String),
}

/// The pointer on its way.
#[derive(Clone, Debug)]
pub(crate) struct Glide {
    pub from: Pos2,
    pub to: Pos2,
    pub takes: f32,
    pub gone: f32,
    /// Where it's going was seen again where it was: it isn't moving
    /// (a list being scrolled is, for a moment after the wheel).
    pub still: bool,
}

/// As things were before a step, to go back to.
#[derive(Clone)]
pub(crate) struct Before {
    pub design: broidy_engine::model::Design,
    pub picked: Vec<broidy_engine::model::ObjectId>,
    pub tool: Tool,
}

/// A note beside what it's about.
#[derive(Clone, Debug)]
pub(crate) struct Note {
    pub title: Option<String>,
    pub text: String,
    pub about: Rect,
}

/// The open lesson.
pub(crate) struct Lesson {
    /// The design it was given in, by its tab.
    pub tab: u64,
    pub title: Option<String>,
    pub steps: Vec<Step>,
    /// How many of its steps have been shown through.
    pub shown: usize,
    pub state: State,
    /// It goes on to the next step by itself.
    pub playing: bool,
    /// More steps are on their way: since when, by the window's clock.
    pub more: Option<f64>,
    pub ops: VecDeque<Op>,
    /// Which action of the step is under way, from 0.
    pub action: usize,
    pub glide: Option<Glide>,
    /// How long what's waited for has been waited for.
    pub waited: f32,
    /// As things were before each step shown, and the one showing.
    pub befores: Vec<Before>,
    /// How many of its steps there's no going back before: those shown
    /// on a copy that was let go of, as Split was put off, the person
    /// having worked on their own side.
    pub floor: usize,
    /// It was given to be shown in Split from its first step.
    pub practice: bool,
    /// The call that waits to be told how it went.
    pub call: Option<Caller>,
    /// Why the step couldn't be shown: as the agent is told, and as
    /// the bar says it.
    pub failed: Option<(String, String)>,
    pub pointer: Pos2,
    pub down: Option<PointerButton>,
    pub held: Held,
    pub note: Option<Note>,
    pub outline: Option<Rect>,
    /// Where it pressed, and when.
    pub rings: Vec<(Pos2, f64)>,
    /// The step is being finished at once, for the one after it.
    pub hurry: bool,
    /// The step after this one is shown, then it waits.
    pub one_more: bool,
    /// It's been taken a step at a time: its last note stays up.
    pub by_hand: bool,
    /// The person left it for another design and came back: it goes on
    /// when they say, and is theirs from then on.
    pub theirs: bool,
    /// A click is under way.
    pub clicking: bool,
    /// Where the teacher's button was last let go, and when by the
    /// window's clock.
    pub let_go: Option<(Pos2, f64)>,
    /// Pause was pressed in the middle of a click: it's paused once
    /// the click is over.
    pub pausing: bool,
    /// What a panel's being brought into view has taken so far.
    pub hops: u8,
    /// The kind's tile of the Stitch panel being pressed: the kind, as
    /// the engine names it and as the tile does.
    pub tile: Option<(&'static str, &'static str)>,
    /// The gap before the next step, left to wait.
    pub gap: f32,
    /// When it was done, to fade the pointer.
    pub done_at: Option<f64>,
    /// The person went to another design: it waits out of sight.
    pub away: bool,
    /// The view as it was before the teacher changed it by itself.
    pub view_was: Option<(f32, Vec2)>,
    /// A step set the view itself: it isn't put back.
    pub view_set: bool,
    /// The window's own menus are drawn for it, where they're the
    /// system's.
    pub menus: bool,
    /// What its card in the chat goes by: a lesson the Agent panel's
    /// teacher gave, or one opened again from its card.
    pub id: Option<String>,
    /// The Agent panel's teacher gave it: and how many messages the
    /// person had sent by then.
    pub panels: Option<u64>,
    /// As it's kept, to be kept again as it changes. (None for one
    /// opened again: it's kept already, as it was given.)
    pub keeping: Option<crate::lessons::Kept>,
    /// How the cloth is looked at for it, where it was opened again,
    /// and how the person had it: given back at the end.
    pub look: Option<(crate::settings::Look, crate::settings::Look)>,
    /// The window as it was when the lesson began, for the steps that
    /// join it later to be rehearsed from its beginning. (None: they
    /// aren't rehearsed.)
    pub staged: Option<Arc<crate::rehearsal::Staged>>,
    /// What a video of it opens on, where that's another thing than
    /// its title.
    pub video_title: Option<String>,
}

/// What a rehearsal is for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Purpose {
    /// A lesson of its own, shown once it's through.
    Fresh,
    /// A draft: tried, and nothing shown.
    Draft,
    /// Steps that join the open lesson, which has so many already.
    Join(usize),
}

/// A lesson being rehearsed out of sight, and who waits for it.
pub(crate) struct Rehearsing {
    pub running: crate::rehearsal::Running,
    pub purpose: Purpose,
    /// The steps the call gave (for a lesson that's joined: those that
    /// join it), and as they were given.
    pub given: crate::lesson::Given,
    pub raw: serde_json::Value,
    /// The Agent panel's own teacher's, and how many messages the
    /// person had sent by then.
    pub panels: Option<u64>,
    pub caller: Caller,
    /// The design it's for, by its tab; and the window as it was.
    pub tab: u64,
    pub staged: Arc<crate::rehearsal::Staged>,
    /// A picture's plan, all of it: what's rehearsed in place of the
    /// steps given, which are the first of it. Each step as `teach`
    /// takes one.
    pub whole: Option<Vec<serde_json::Value>>,
}

/// A lesson drafted: tried out of sight, and shown when asked.
pub(crate) struct Draft {
    pub given: crate::lesson::Given,
    pub raw: serde_json::Value,
    pub panels: Option<u64>,
    pub tab: u64,
    pub staged: Arc<crate::rehearsal::Staged>,
}

/// One side of a lesson in Split, while it isn't the one in front:
/// its design, with what's picked of it and its own changes to go back
/// over; how its cloth is looked at, and what its tool is in the middle
/// of; and the tool that's in hand there.
pub(crate) struct Side {
    pub document: crate::document::Document,
    pub canvas: crate::canvas::Canvas,
    pub tool: Tool,
}

/// A lesson in Split: shown on the teacher's copy of the design, at the
/// left, beside the person's own, at the right. One of the two is in
/// front, in the design's tab, as a design is; the other is here.
pub(crate) struct Split {
    /// The design it's on, by its tab.
    pub tab: u64,
    /// The side that isn't in front: the person's own while the teacher
    /// works, the teacher's copy the rest of the time.
    pub other: Side,
    /// The teacher's copy is the one in front.
    pub teachers: bool,
    /// How many changes the person's design had seen when the copy was
    /// made of it, or it was last made the copy's: as many still, they
    /// haven't worked on their side.
    pub untouched: u64,
    /// Update was pressed while the copy was in front: it's done when
    /// theirs next is.
    pub update: bool,
    /// The frame the sides last changed at: the window is laid out
    /// again before the teacher goes on in it.
    pub turned: u64,
}

/// A lesson in Split, as a test (or anything outside) may know it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Halves {
    /// The teacher's copy is the one in front.
    pub teachers: bool,
    /// The room on the screen the teacher's cloth has, and the person's.
    pub teacher: Rect,
    pub yours: Rect,
    /// How each cloth is looked at, the teacher's first: how far it's
    /// zoomed, and the point of the cloth in the middle of its room.
    pub looks: [(f32, Vec2); 2],
}

/// The two halves of the room the cloth has, the left and the right: a
/// line 1 wide between them.
pub(crate) fn halves(whole: Rect) -> (Rect, Rect) {
    let middle = whole.center().x.round();
    let left = Rect::from_min_max(whole.min, pos2(middle - 0.5, whole.max.y));
    let right = Rect::from_min_max(pos2(middle + 0.5, whole.min.y), whole.max);
    (left, right)
}

/// How tall the foot of a half is kept for its tag: the bars that sit
/// at the cloth's foot sit over it.
pub(crate) const TAGS: f32 = 30.0;

/// What was asked for at the foot of a half.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Tagged {
    Update,
}

/// The tag at the foot of a half, in its middle: the teacher's in its
/// blue, the person's in grey with Update beside it. What was asked
/// for there, and Update's own button, for a press of the person's to
/// reach it while the window is the teacher's.
pub(crate) fn tags(ui: &mut egui::Ui, teachers: Rect, yours: Rect) -> (Option<Tagged>, Option<u64>) {
    let colors = theme::palette(ui.ctx());
    let said = &words().teach;
    let font = theme::font(11.0, MEDIUM);
    let pill = |ui: &mut egui::Ui, said: &str, left: f32, middle: f32, ground: Color32| {
        let words = ui
            .painter()
            .layout_no_wrap(said.to_string(), font.clone(), Color32::WHITE);
        let size = words.size() + vec2(14.0, 6.0);
        let rect = Rect::from_min_size(pos2(left, (middle - size.y / 2.0).round()), size);
        let shown = ui.interact(rect, ui.scope_id().with(said), Sense::hover());
        shown.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, said));
        ui.painter().rect_filled(rect, CornerRadius::same(255), ground);
        ui.painter().galley(rect.min + vec2(7.0, 3.0), words, Color32::WHITE);
        rect
    };
    let wide = |ui: &egui::Ui, said: &str, font: egui::FontId| {
        (ui.painter().layout_no_wrap(said.to_string(), font, Color32::WHITE))
            .size()
            .x
    };
    let middle = teachers.bottom() - TAGS / 2.0 - 2.0;
    let tag = wide(ui, said.teacher, font.clone()) + 14.0;
    pill(
        ui,
        said.teacher,
        (teachers.center().x - tag / 2.0).round(),
        middle,
        BLUE,
    );
    // The person's own: its tag, and Update.
    let button = (wide(ui, said.update, theme::font(12.0, MEDIUM)) + 22.0).ceil();
    let tag = wide(ui, said.your_design, font.clone()) + 14.0;
    let left = (yours.center().x - (tag + 6.0 + button) / 2.0).round();
    let middle = yours.bottom() - TAGS / 2.0 - 2.0;
    let tagged = pill(ui, said.your_design, left, middle, Color32::from_gray(110));
    let rect = Rect::from_min_size(pos2(tagged.right() + 6.0, middle - 11.0), vec2(button, 22.0));
    let words = egui::RichText::new(said.update)
        .font(theme::font(12.0, MEDIUM))
        .color(colors.text);
    let update = egui::Button::new(words)
        .wrap_mode(egui::TextWrapMode::Extend)
        .fill(colors.bar)
        .stroke(Stroke::new(1.0, colors.divider))
        .corner_radius(CornerRadius::same(6));
    let pressed = ui.put(rect, update);
    pressed.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, said.update_name));
    let id = pressed.id.value();
    let asked = pressed
        .on_hover_text(said.update_hint)
        .clicked()
        .then_some(Tagged::Update);
    (asked, Some(id))
}

/// Asking the teacher from the lesson's bar: for as long as a lesson
/// is open.
#[derive(Default)]
pub(crate) struct Asking {
    /// The field is shown.
    pub open: bool,
    pub draft: String,
    /// The field is to have the keys.
    pub focus: bool,
    /// It has them.
    pub typing: bool,
    /// A question was sent, and its answer isn't there yet.
    pub waiting: Option<String>,
    /// What's waited for is no answer to a question of the person's:
    /// it's the teacher's word on how the lesson came out.
    pub looked_at: bool,
    /// Each question answered in words, and its answer.
    pub answers: Vec<(String, String)>,
    /// Which of them is shown.
    pub showing: Option<usize>,
    /// The field was asked for from outside the bar: the tools' bar's
    /// Agent button, or Ask Agent….
    pub wanted: bool,
}

impl Lesson {
    /// A step is under way: begun, and not shown through yet.
    pub fn under_way(&self) -> bool {
        self.befores.len() > self.shown
    }

    /// The step the lesson is at: the one under way or that couldn't
    /// be shown, or else the last shown (0 before any). Between two
    /// steps, and while one is taken back, it's still the last shown.
    pub fn at(&self) -> usize {
        match self.state {
            State::Stopped => self.shown + 1,
            State::Showing | State::Paused if self.under_way() => self.shown + 1,
            _ => self.shown,
        }
    }

    /// The step on the bar, from 1: the one the lesson is at (the
    /// first, before any).
    pub fn on_bar(&self) -> usize {
        self.at().clamp(1, self.steps.len().max(1))
    }

    /// "step 2 of 5".
    pub fn place(&self) -> String {
        format!("step {} of {}", self.on_bar(), self.steps.len())
    }

    /// Whether the window is the teacher's.
    pub fn acting(&self) -> bool {
        !self.away && matches!(self.state, State::Showing | State::Paused)
    }

    /// Whether there's a step to go back to, and the lesson's start.
    pub fn can_step_back(&self) -> bool {
        self.befores.len() > self.floor && self.befores.len() >= self.shown
    }

    pub fn can_go_back(&self) -> bool {
        self.floor == 0 && !self.befores.is_empty()
    }

    /// Answers the call that waits, if one does.
    pub fn answer(&mut self, answer: Answer) {
        if let Some(call) = self.call.take() {
            let _ = call.send(answer);
        }
    }
}

/// What the app has of the teacher.
pub struct Teacher {
    /// What the window is drawn in.
    pub(crate) ctx: egui::Context,
    pub(crate) wire: Arc<Mutex<Wire>>,
    pub(crate) lesson: Option<Lesson>,
    /// The bar is folded into the corner: for as long as the app runs.
    pub(crate) collapsed: bool,
    /// Where the last lesson left the pointer.
    pub(crate) left_at: Option<Pos2>,
    /// The window's clock at the last frame.
    pub(crate) last: f64,
    /// A step that failed after its call was answered: told to the
    /// next call.
    pub(crate) untold: Option<String>,
    /// What was on the screen the last time an agent was told what's
    /// there, a control it named not being: the same isn't listed a
    /// second time. (A rehearsing copy is given this, and gives its
    /// own back.)
    pub(crate) listed: Option<u64>,
    /// The window is being drawn: a command asked for now is asked for
    /// in it (while the window is the teacher's, by the teacher's own
    /// hand); one asked for between drawings is the system's menus'.
    pub(crate) showing: bool,
    pub(crate) frame: u64,
    /// The frame something was last handed to the window for it to
    /// answer (a press, a key, a letter): it has it at the frame after,
    /// and what came of it is there to see at the one after that.
    pub(crate) sent: u64,
    /// The lesson's time gone by while that was waited for: counted
    /// toward what's waited for next.
    pub(crate) owed: f32,
    /// What was reached for outside the design, as it's refused.
    pub(crate) refused: Option<String>,
    /// The file Import is to take.
    pub(crate) file: Option<std::path::PathBuf>,
    /// Who has the window say what's in it, as far as the teacher
    /// knows.
    pub(crate) tree: Tree,
    /// The readings of the screen that wait for it to be drawn.
    pub(crate) readings: Vec<(Sender<Answer>, u8)>,
    /// The parts of the window, as last drawn.
    pub(crate) regions: Vec<Mark>,
    /// A command of the person's own on their files or designs, chosen
    /// from the system's menus while the window was the teacher's: the
    /// step is taken back first, then it's theirs. And whether that
    /// was begun.
    pub(crate) theirs: Option<(crate::app::Command, bool)>,
    /// As the person had things before the lesson, for End.
    pub(crate) kept: Option<Kept>,
    /// Asking the teacher from the bar.
    pub(crate) asking: Asking,
    /// The lesson being rehearsed out of sight, while one is.
    pub(crate) rehearsing: Option<Rehearsing>,
    /// How many rehearsals have been begun. (For a test.)
    pub(crate) rehearsals: usize,
    /// The lesson drafted last, until it's shown or another call comes.
    pub(crate) draft: Option<Draft>,
    /// Why the last rehearsal refused a lesson: refused for the very
    /// same reason twice running, the lesson is shown, and the window
    /// judges.
    pub(crate) refused_last: Option<String>,
    /// What the agent was last told a design has, and which design.
    pub(crate) told: Option<(u64, Vec<crate::rehearsal::Seen>)>,
    /// The open lesson is in Split: the side that isn't in front, and
    /// how the two stand.
    pub(crate) split: Option<Split>,
    /// The room the cloth has in the window, rulers and all, as it was
    /// last drawn: what Split cuts in two.
    pub(crate) room: Rect,
    /// The pictures that have been read (see [`crate::drawing`]), the
    /// last read last: what a lesson lays, by its file's path.
    pub(crate) pictures: Vec<crate::drawing::Picture>,
    /// The plan that draws a picture: the one made last.
    pub(crate) plan: Option<crate::drawing::Plan>,
    /// The picture shown early, before a lesson has laid it.
    pub(crate) early: Option<Early>,
    /// The video of the open lesson being made out of sight, while one
    /// is (see [`crate::film`]).
    pub(crate) filming: Option<crate::film::Filming>,
    /// The video asked for last, while it's made out of sight: what's
    /// recorded in the window where it can't be.
    pub(crate) video_asked: Option<crate::film::Asked>,
    /// The video of the open lesson being recorded in the window, where
    /// it couldn't be made out of sight.
    pub(crate) recording: Option<crate::app::recording::Recording>,
    /// What the bar says of the last one: that it was saved, and as
    /// what, or why it couldn't be.
    pub(crate) video_said: Option<VideoSaid>,
    /// This is a copy of the app a video is made on: what's drawn over
    /// the window for the person alone isn't drawn in it.
    pub(crate) filmed: bool,
    /// On a copy a video is made of: the pace its lesson is shown at
    /// in place of the bar's speed; whether the pointer jumps from one
    /// place to the next (Quick Cuts); and whether the lesson stays
    /// where it is for now, the camera being on its way.
    pub(crate) pace: Option<f32>,
    pub(crate) quick: bool,
    pub(crate) stay: bool,
    /// Of the video made last, or being made: how many stays its camera
    /// has off the cloth, and how often it set off for somewhere else.
    pub(crate) video_camera: (u32, u32),
    /// How the making of the last video stands or stood, and a number
    /// that's another whenever it has gone on: for a test to say and to
    /// wait by, and nothing the window shows.
    pub(crate) video_told: Option<crate::film::Told>,
    pub(crate) video_went: u64,
}

/// What the bar says of the last video.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum VideoSaid {
    /// Where it is.
    Saved(std::path::PathBuf),
    /// Why there's none, as it's said.
    Failed(String),
}

/// A picture the Agent panel's teacher has read, shown faintly where
/// it will be laid until a lesson lays it: it's no part of the design.
#[derive(Clone, Debug)]
pub(crate) struct Early {
    /// The design it's shown on, by its tab.
    pub tab: u64,
    /// What's drawn of it: the picture as the design's own are kept.
    pub image: broidy_engine::model::Image,
    /// Where: what takes it as a square of one by one to the page.
    pub place: broidy_engine::geom::Transform,
    /// The teacher's turn was seen under way since: once it's over
    /// with no lesson open, the picture goes.
    pub turn: bool,
}

/// Who has the window say what's in it: the tree of its controls, which
/// a lesson finds them in, and which is made at each drawing only while
/// something asks for it (it isn't free).
///
/// Whether a drawing says it is asked of that drawing, each time
/// ([`said`]). It was once reckoned from the drawings before, and a
/// real window, whose tree is off until it's asked for, was taken to be
/// read by something else from the first time the teacher stopped
/// asking: the drawing it's turned off in still says it. After that the
/// teacher never asked again, and no lesson found a control.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Tree {
    /// The teacher doesn't ask for it.
    #[default]
    Unasked,
    /// The teacher turned it on, and turns it off.
    Ours,
    /// It was on already when the teacher came to want it: something
    /// else reads the window (a screen reader, through eframe), and
    /// it's left as it is.
    Theirs,
}

/// Whether the drawing under way says what's in the window.
pub(crate) fn said(ctx: &egui::Context) -> bool {
    ctx.has_accesskit_node(egui::accesskit_root_id())
}

/// As the person had things before a lesson.
#[derive(Clone)]
pub(crate) struct Kept {
    pub tool: Tool,
    pub settings: crate::settings::Settings,
    pub assistant: bool,
}

impl Teacher {
    pub fn new(ctx: &egui::Context) -> Teacher {
        let wire = Arc::new(Mutex::new(Wire::default()));
        ctx.add_plugin(Hooks(wire.clone()));
        Teacher {
            ctx: ctx.clone(),
            wire,
            lesson: None,
            collapsed: false,
            left_at: None,
            last: 0.0,
            untold: None,
            listed: None,
            showing: false,
            frame: 0,
            sent: 0,
            owed: 0.0,
            refused: None,
            file: None,
            tree: Tree::Unasked,
            readings: Vec::new(),
            regions: Vec::new(),
            theirs: None,
            kept: None,
            asking: Asking::default(),
            rehearsing: None,
            rehearsals: 0,
            draft: None,
            refused_last: None,
            told: None,
            split: None,
            pictures: Vec::new(),
            plan: None,
            early: None,
            room: Rect::NOTHING,
            filming: None,
            video_asked: None,
            recording: None,
            video_said: None,
            filmed: false,
            pace: None,
            quick: false,
            stay: false,
            video_camera: (0, 0),
            video_told: None,
            video_went: 0,
        }
    }

    pub(crate) fn wire(&self) -> std::sync::MutexGuard<'_, Wire> {
        held(&self.wire)
    }

    /// Whether the window is the teacher's.
    pub fn acting(&self) -> bool {
        self.lesson.as_ref().is_some_and(Lesson::acting)
    }

    /// The part of the window a region is.
    pub(crate) fn region(&self, region: Region) -> Option<Rect> {
        (self.regions.iter().rev())
            .find(|(there, ..)| *there == region)
            .map(|(_, rect, _)| *rect)
    }

    /// The Ui a part of the window is drawn in, where it said.
    pub(crate) fn owner(&self, region: Region) -> Option<u64> {
        (self.regions.iter().rev())
            .find(|(there, ..)| *there == region)
            .map(|(.., within)| *within)
            .filter(|within| *within != 0)
    }

    /// Whether a control is out of sight where it is: drawn in a part
    /// of the window, and outside what's seen of that.
    pub(crate) fn clipped(&self, node: &Node) -> bool {
        (self.regions.iter()).any(|(_, rect, within)| {
            // (Its middle a little way in: a sliver of it is no place to press.)
            *within != 0 && node.within.contains(within) && !rect.shrink(3.0).contains(node.rect.center())
        })
    }
}

// --- what's drawn over the window ------------------------------------------------------------

fn over(ctx: &egui::Context) -> egui::Painter {
    ctx.layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::unique("the teacher's pointer"),
    ))
}

fn tag(painter: &egui::Painter, at: Pos2, said: &str, ground: Color32) {
    let words = painter.layout_no_wrap(said.to_string(), theme::font(11.0, MEDIUM), Color32::WHITE);
    let rect = Rect::from_min_size(at, words.size() + vec2(14.0, 6.0));
    let round = CornerRadius::same(255);
    painter.rect_filled(rect.translate(vec2(0.0, 1.0)), round, Color32::from_black_alpha(40));
    painter.rect_filled(rect, round, ground);
    painter.galley(rect.min + vec2(7.0, 3.0), words, Color32::WHITE);
}

/// The teacher's pointer: an arrow in its blue with a white edge, a
/// glow behind it and its tag under it; where the tool in hand draws
/// a pointer of its own, over the cloth, a ring round that one, a
/// line 1 wide with nothing behind it, as the lines over the cloth
/// are.
pub(crate) fn pointer(ctx: &egui::Context, at: Pos2, strength: f32, ring: bool) {
    if strength <= 0.01 {
        return;
    }
    let painter = over(ctx);
    let blue = |share: f32| BLUE.gamma_multiply(share * strength);
    if ring {
        painter.circle_stroke(at, 12.0, Stroke::new(1.0, blue(1.0)));
    } else {
        arrow(&painter, at, 1.3, strength);
    }
    tag(&painter, at + vec2(14.0, 24.0), words().teach.teacher, blue(1.0));
}

/// The teacher's arrow, with the glow round its tip: so many times as
/// large as it's drawn from (1.3 in the window), and so strong.
pub(crate) fn arrow(painter: &egui::Painter, at: Pos2, scale: f32, strength: f32) {
    let blue = |share: f32| BLUE.gamma_multiply(share * strength);
    {
        for (radius, share) in [(32.0, 0.06), (23.0, 0.10), (15.0, 0.17)] {
            painter.circle_filled(at, radius * scale / 1.3, blue(share));
        }
        let arrow = |points: &[(f32, f32)], by: Vec2| -> Vec<Pos2> {
            (points.iter()).map(|(x, y)| at + vec2(*x, *y) * scale + by).collect()
        };
        let head = [(0.0, 0.0), (0.0, 16.0), (11.5, 11.5)];
        let tail = [(3.4, 12.0), (6.2, 18.4), (8.8, 17.2), (6.0, 10.9)];
        let whole = [
            (0.0, 0.0),
            (0.0, 16.0),
            (3.7, 12.7),
            (6.2, 18.4),
            (8.8, 17.2),
            (6.4, 11.6),
            (11.5, 11.5),
        ];
        let shadow = Color32::from_black_alpha((70.0 * strength) as u8);
        for part in [&head[..], &tail[..]] {
            painter.add(egui::Shape::convex_polygon(
                arrow(part, vec2(1.0, 2.0)),
                shadow,
                Stroke::NONE,
            ));
        }
        for part in [&head[..], &tail[..]] {
            painter.add(egui::Shape::convex_polygon(
                arrow(part, Vec2::ZERO),
                blue(1.0),
                Stroke::NONE,
            ));
        }
        let edge = Stroke::new(1.8, Color32::WHITE.gamma_multiply(strength));
        painter.add(egui::Shape::closed_line(arrow(&whole, Vec2::ZERO), edge));
    }
}

/// The person's own pointer's tag, while the window is the teacher's.
pub(crate) fn you(ctx: &egui::Context, at: Pos2) {
    tag(
        &over(ctx),
        at + vec2(14.0, 20.0),
        words().teach.you,
        Color32::from_gray(110),
    );
}

/// What the teacher is at, outlined: 3 outside it, in the blue, with
/// two wider, fainter lines round it; brighter and fainter by turns
/// while the teacher works.
pub(crate) fn outline(ctx: &egui::Context, rect: Rect, working: bool, time: f64) {
    let painter = over(ctx);
    let bright = if working {
        0.75 + 0.25 * (time * 5.0).sin() as f32
    } else {
        1.0
    };
    let round = CornerRadius::same(6);
    let rect = rect.expand(3.0);
    for (wide, share) in [(9.0, 0.10), (5.5, 0.22), (2.0, 1.0)] {
        let line = Stroke::new(wide, BLUE.gamma_multiply(share * bright));
        painter.rect_stroke(rect, round, line, egui::StrokeKind::Middle);
    }
}

/// A press's ring: growing from 5 to 25 and fading, over half a
/// second; 2 wide, and 1 over the cloth (`thin`).
pub(crate) fn ring(ctx: &egui::Context, at: Pos2, age: f32, thin: bool) {
    let share = (age / 0.5).clamp(0.0, 1.0);
    let wide = if thin { 1.0 } else { 2.0 };
    let line = Stroke::new(wide, BLUE.gamma_multiply(1.0 - share));
    over(ctx).circle_stroke(at, 5.0 + 20.0 * share, line);
}

/// The frame round the window while the teacher has it; in Split,
/// round the teacher's half (`half`) instead.
pub(crate) fn frame(ctx: &egui::Context, half: Option<Rect>, bar: Rect) {
    let line = Stroke::new(2.0, BLUE.gamma_multiply(0.55));
    let Some(half) = half else {
        let rect = ctx.content_rect().shrink(1.0);
        over(ctx).rect_stroke(rect, CornerRadius::ZERO, line, egui::StrokeKind::Middle);
        return;
    };
    // (Round a half the lesson's bar lies across its edge: the line
    // stops at the bar and goes on past it.)
    let rect = half.shrink(1.0);
    let painter = over(ctx);
    for x in [rect.left(), rect.right()] {
        let crossed = bar.x_range().contains(x) && bar.top() < rect.bottom() && bar.bottom() > rect.top();
        if crossed {
            painter.vline(x, rect.top()..=bar.top().max(rect.top()), line);
            painter.vline(x, bar.bottom().min(rect.bottom())..=rect.bottom(), line);
        } else {
            painter.vline(x, rect.y_range(), line);
        }
    }
    for y in [rect.top(), rect.bottom()] {
        let crossed = bar.y_range().contains(y) && bar.left() < rect.right() && bar.right() > rect.left();
        if crossed {
            painter.hline(rect.left()..=bar.left().max(rect.left()), y, line);
            painter.hline(bar.right().min(rect.right())..=rect.right(), y, line);
        } else {
            painter.hline(rect.x_range(), y, line);
        }
    }
}

/// A note, beside what it's about: to its right, else its left, else
/// under it, else over it; on the screen, and off the lesson's bar.
/// Faint while the person's pointer is over it. Where it was drawn.
pub(crate) fn note(ctx: &egui::Context, note: &Note, bar: Option<Rect>, person: Option<Pos2>) -> Rect {
    let painter = over(ctx);
    let screen = ctx.content_rect().shrink(8.0);
    let body = painter.layout(note.text.clone(), theme::font(12.5, MEDIUM), Color32::WHITE, 250.0);
    let title = (note.title.clone()).map(|title| painter.layout(title, theme::font(13.0, BOLD), Color32::WHITE, 250.0));
    let title_tall = title.as_ref().map_or(0.0, |title| title.size().y + 4.0);
    let wide = body.size().x.max(title.as_ref().map_or(0.0, |title| title.size().x));
    let size = vec2(wide + 20.0, body.size().y + title_tall + 14.0);
    let about = note.about;
    let gap = 14.0;
    let places = [
        pos2(about.right() + gap, about.center().y - size.y / 2.0),
        pos2(about.left() - gap - size.x, about.center().y - size.y / 2.0),
        pos2(about.center().x - size.x / 2.0, about.bottom() + gap),
        pos2(about.center().x - size.x / 2.0, about.top() - gap - size.y),
    ];
    let fits = |at: &Pos2| {
        let rect = Rect::from_min_size(*at, size);
        screen.contains_rect(rect) && bar.is_none_or(|bar| !bar.intersects(rect))
    };
    let at = places.iter().copied().find(fits).unwrap_or_else(|| {
        // (Nowhere whole: kept on the screen, and under the bar.)
        let mut at = places[0];
        at.x = at.x.clamp(screen.left(), (screen.right() - size.x).max(screen.left()));
        at.y = at.y.clamp(screen.top(), (screen.bottom() - size.y).max(screen.top()));
        if let Some(bar) = bar.filter(|bar| bar.intersects(Rect::from_min_size(at, size))) {
            at.y = bar.bottom() + 6.0;
        }
        at
    });
    let rect = Rect::from_min_size(at, size);
    let share = if person.is_some_and(|person| rect.contains(person)) {
        0.15
    } else {
        1.0
    };
    let ink = Color32::WHITE.gamma_multiply(share);
    painter.rect_filled(rect, CornerRadius::same(8), NOTE.gamma_multiply(share));
    // A stem toward what it's about.
    let toward = rect.clamp(about.center());
    let stem = Stroke::new(1.0, NOTE.gamma_multiply(share));
    if toward.distance(about.center()) > 30.0 {
        let end = about.clamp(toward);
        painter.line_segment([toward, end], stem);
        painter.circle_filled(end, 2.5, NOTE.gamma_multiply(share));
    }
    let mut down = rect.top() + 7.0;
    if let Some(title) = title {
        painter.galley_with_override_text_color(pos2(rect.left() + 10.0, down), title, ink);
        down += title_tall;
    }
    painter.galley_with_override_text_color(pos2(rect.left() + 10.0, down), body, ink);
    rect
}

// --- the lesson's bar ----------------------------------------------------------------------

/// What the bar shows.
pub(crate) struct Bar {
    pub step: usize,
    pub steps: usize,
    pub more: bool,
    /// The tool in hand, while the lesson is under way.
    pub tool: Option<Tool>,
    pub says: String,
    /// A smaller line under it: why a step couldn't be shown.
    pub under: Option<String>,
    /// The step couldn't be shown.
    pub amber: bool,
    /// Every step was shown and none is on its way.
    pub whole: bool,
    pub playing: bool,
    pub finished: bool,
    pub can_go_back: bool,
    /// There's a step before this one to go back to.
    pub can_step_back: bool,
    pub speed: f32,
    pub collapsed: bool,
    /// The teacher can be asked, from here: none where there's no agent
    /// to ask.
    pub ask: Option<AskBar>,
    /// The lesson is in Split.
    pub split: bool,
    pub video: VideoBar,
}

/// How the lesson's video stands, for the bar.
#[derive(Default)]
pub(crate) struct VideoBar {
    /// One can be asked for now.
    pub can: bool,
    /// The shape the last one was made in.
    pub shape: crate::film::Shape,
    /// Whether Quick Cuts is ticked.
    pub quick: bool,
    /// One is being made: how far it has come, 0 to 1, and how much
    /// longer it takes, as it's said, where that's known.
    pub making: Option<(f32, Option<String>)>,
    /// What's said of the last one, and whether that's that it failed.
    pub said: Option<(String, bool)>,
}

/// How asking the teacher stands, for the bar.
pub(crate) struct AskBar {
    /// A question is with the teacher.
    pub thinking: bool,
    /// The lesson has more to show: Go on, under the latest answer.
    pub go_on: bool,
}

/// What was asked for in the bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Asked {
    End,
    Replay,
    Previous,
    /// Play, or Pause.
    Toggle,
    Next,
    Speed,
    Collapse(bool),
    /// The field for a question, shown or put away.
    Ask,
    /// The field put away, with Escape.
    PutAway,
    /// What's written there sent.
    Send,
    /// The answer put away, and the lesson played on.
    GoOn,
    /// Another of the answers shown.
    Answer(usize),
    /// Split, put on or off.
    Split,
    /// A video of the lesson, in this shape.
    Video(crate::film::Shape),
    /// Quick Cuts, under Video…, ticked or unticked.
    VideoCuts(bool),
    /// The one being made given up.
    VideoCancel,
}

fn badge(ui: &mut egui::Ui, bar: &Bar) {
    let colors = theme::palette(ui.ctx());
    let said = words();
    let counted = format!("{}/{}{}", bar.step, bar.steps, if bar.more { "+" } else { "" });
    let ink = if bar.amber { colors.warning } else { colors.accent };
    let figures = (ui.painter()).layout_no_wrap(counted, theme::font(12.0, BOLD), ink);
    let (rect, response) = ui.allocate_exact_size(figures.size() + vec2(14.0, 8.0), Sense::hover());
    let step = said.teach.step_of.replacen("{}", &bar.step.to_string(), 1);
    let mut read = step.replacen("{}", &bar.steps.to_string(), 1);
    if bar.more {
        read = format!("{read}, {}", said.teach.more_to_come);
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &read));
    ui.painter()
        .rect_filled(rect, CornerRadius::same(6), theme::faded(ink, 0.14));
    ui.painter().galley(rect.min + vec2(7.0, 4.0), figures, ink);
}

fn end(ui: &mut egui::Ui, bar: &Bar) -> bool {
    let colors = theme::palette(ui.ctx());
    let said = &words().teach;
    let mut words = egui::RichText::new(said.end).font(theme::font(13.0, MEDIUM));
    let mut button = egui::Button::new(words.clone()).corner_radius(CornerRadius::same(6));
    if bar.whole {
        // What there is left to press.
        words = words.color(colors.on_accent);
        button = egui::Button::new(words)
            .fill(colors.accent)
            .corner_radius(CornerRadius::same(6));
    }
    let hint = if bar.whole { said.end_done_hint } else { said.end_hint };
    ui.add(button).on_hover_text(hint).clicked()
}

/// Said over the cloth while a lesson is tried out of sight, where its
/// bar will be (`top`: how far down the window): nothing to press.
pub(crate) fn preparing(ctx: &egui::Context, view: Rect, top: f32) {
    let colors = theme::palette(ctx);
    let said = words().teach.preparing;
    egui::Area::new(egui::Id::unique("a lesson being prepared"))
        .order(egui::Order::Middle)
        .constrain_to(view)
        .pivot(Align2::CENTER_TOP)
        .fixed_pos(pos2(view.center().x, top))
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(colors.bar)
                .stroke(Stroke::new(1.0, colors.divider))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(egui::Margin::symmetric(10, 7))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.add(egui::Spinner::new().size(13.0).color(colors.text_secondary));
                        let words = egui::RichText::new(said)
                            .font(theme::font(13.0, MEDIUM))
                            .color(colors.text);
                        ui.add(egui::Label::new(words).selectable(false));
                    });
                });
        });
}

/// Said over the cloth for a moment where a lesson's video is recorded
/// in the window: nothing to press.
pub(crate) fn recording_here(ctx: &egui::Context, view: Rect) {
    let colors = theme::palette(ctx);
    let said = words().teach.video.here;
    egui::Area::new(egui::Id::unique("a video recorded here"))
        .order(egui::Order::Middle)
        .constrain_to(view)
        .pivot(Align2::CENTER_TOP)
        .fixed_pos(pos2(view.center().x, view.top() + 12.0))
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(colors.bar)
                .stroke(Stroke::new(1.0, colors.divider))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(egui::Margin::symmetric(10, 7))
                .show(ui, |ui| {
                    let words = egui::RichText::new(said)
                        .font(theme::font(13.0, MEDIUM))
                        .color(colors.text);
                    ui.add(egui::Label::new(words).selectable(false));
                });
        });
}

/// A thin line just outside the part of the window a video recorded in
/// it shows, for whoever watches the window meanwhile.
pub(crate) fn filmed_part(ctx: &egui::Context, seen: Rect) {
    let colors = theme::palette(ctx);
    let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("what a video shows"));
    ctx.layer_painter(layer).rect_stroke(
        seen.expand(2.0),
        0.0,
        Stroke::new(1.0, colors.accent),
        egui::StrokeKind::Outside,
    );
}

/// The lesson's bar, over the cloth: at the middle of its top edge,
/// or, folded, in its top left corner. What was asked for in it, and
/// where it was drawn.
pub(crate) fn bar(ctx: &egui::Context, view: Rect, bar: &Bar, asking: &mut Asking) -> (Option<Asked>, Rect) {
    asking.typing = false;
    let colors = theme::palette(ctx);
    let said = &words().teach;
    let mut asked = None;
    let ink = if bar.amber { colors.warning } else { colors.text };
    let framed = egui::Frame::new()
        .fill(colors.bar)
        .stroke(Stroke::new(1.0, colors.divider))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(egui::Margin::symmetric(10, 8));
    let area = egui::Area::new(bar_id()).order(egui::Order::Middle).constrain_to(view);
    if bar.collapsed {
        let shown = area
            .pivot(Align2::LEFT_TOP)
            .fixed_pos(view.left_top() + vec2(10.0, 10.0))
            .show(ctx, |ui| {
                framed.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        badge(ui, bar);
                        let room = (view.width() - 220.0).clamp(80.0, 360.0);
                        let words = egui::RichText::new(&bar.says)
                            .font(theme::font(13.0, MEDIUM))
                            .color(ink);
                        ui.scope(|ui| {
                            ui.set_max_width(room);
                            ui.add(egui::Label::new(words).truncate().selectable(false));
                        });
                        if end(ui, bar) {
                            asked = Some(Asked::End);
                        }
                        if widgets::icon_button(ui, Icon::Opened, said.expand, 26.0).clicked() {
                            asked = Some(Asked::Collapse(false));
                        }
                    });
                });
            });
        return (asked, shown.response.rect);
    }
    let wide = (view.width() - 24.0).clamp(240.0, 600.0);
    let shown = area
        .pivot(Align2::CENTER_TOP)
        .fixed_pos(pos2(view.center().x, view.top() + 10.0))
        .show(ctx, |ui| {
            framed.show(ui, |ui| {
                ui.set_width(wide - 22.0);
                ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    if widgets::icon_button(ui, Icon::Up, said.collapse, 26.0).clicked() {
                        asked = Some(Asked::Collapse(true));
                    }
                    if end(ui, bar) {
                        asked = Some(Asked::End);
                    }
                    ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                        badge(ui, bar);
                        if let Some(tool) = bar.tool {
                            let (sign, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                            crate::icons::paint(
                                ui.painter(),
                                tool.icon(),
                                sign.translate(vec2(0.0, 3.0)),
                                colors.icon(),
                            );
                            let name = egui::RichText::new(tool.name())
                                .font(theme::font(12.0, MEDIUM))
                                .color(colors.text_secondary);
                            // (On the sentence's own line of writing, which
                            // is the larger.)
                            ui.vertical(|ui| {
                                ui.add_space(3.0);
                                ui.add(egui::Label::new(name).selectable(false));
                            });
                        }
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            let words = egui::RichText::new(&bar.says)
                                .font(theme::font(14.5, MEDIUM))
                                .color(ink);
                            ui.add(egui::Label::new(words).wrap().selectable(false));
                            if let Some(under) = &bar.under {
                                let words = egui::RichText::new(under)
                                    .font(theme::font(12.0, MEDIUM))
                                    .color(colors.text_secondary);
                                ui.add(egui::Label::new(words).wrap().selectable(false));
                            }
                            if bar.whole && bar.can_go_back {
                                let again = egui::RichText::new(said.again)
                                    .font(theme::font(13.0, MEDIUM))
                                    .color(colors.accent);
                                let link = ui.add(egui::Label::new(again).selectable(false).sense(Sense::click()));
                                link.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, said.again));
                                if link.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if link.clicked() {
                                    asked = Some(Asked::Replay);
                                }
                            }
                            // And, where a video of it can be made now: in
                            // the shape used last, with no menu.
                            if bar.whole && bar.finished && bar.video.can && bar.video.making.is_none() {
                                let save = egui::RichText::new(said.video.save_as_video)
                                    .font(theme::font(13.0, MEDIUM))
                                    .color(colors.accent);
                                let link = ui.add(egui::Label::new(save).selectable(false).sense(Sense::click()));
                                link.widget_info(|| {
                                    egui::WidgetInfo::labeled(egui::Role::Link, true, said.video.save_as_video)
                                });
                                if link.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if link.clicked() {
                                    asked = Some(Asked::Video(bar.video.shape));
                                }
                            }
                        });
                    });
                });
                // Under a rule, what plays it.
                let (rule, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                ui.painter()
                    .hline(rule.x_range(), rule.center().y, Stroke::new(1.0, colors.divider));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let speed = speed_said(bar.speed);
                    let named = format!("{}: {speed}", said.speed);
                    let figures = egui::RichText::new(speed)
                        .font(theme::font(12.0, MEDIUM))
                        .color(colors.text);
                    let button = egui::Button::new(figures)
                        .min_size(vec2(40.0, 26.0))
                        .corner_radius(CornerRadius::same(6));
                    let pressed = ui.add(button);
                    pressed.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &named));
                    if pressed.on_hover_text(said.speed_hint).clicked() {
                        asked = Some(Asked::Speed);
                    }
                    let back = bar.can_go_back;
                    let going = !bar.finished;
                    if widgets::icon_button_when(ui, Icon::BackToStart, said.replay, 26.0, back).clicked() {
                        asked = Some(Asked::Replay);
                    }
                    if widgets::icon_button_when(ui, Icon::PreviousColor, said.previous, 26.0, bar.can_step_back)
                        .clicked()
                    {
                        asked = Some(Asked::Previous);
                    }
                    let (icon, name) = if bar.playing {
                        (Icon::Pause, said.pause)
                    } else {
                        (Icon::Play, said.play)
                    };
                    if widgets::icon_button_chosen_when(ui, icon, name, 26.0, bar.playing, going).clicked() {
                        asked = Some(Asked::Toggle);
                    }
                    if widgets::icon_button_when(ui, Icon::NextColor, said.next, 26.0, going).clicked() {
                        asked = Some(Asked::Next);
                    }
                    // At the right: Split, and the teacher to ask.
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if bar.ask.is_some() {
                            // (Not while a video of the lesson is made.)
                            let can = bar.video.making.is_none();
                            let button = widgets::icon_button_chosen_when(
                                ui,
                                Icon::AskTeacher,
                                said.ask_teacher,
                                26.0,
                                asking.open,
                                can,
                            );
                            if button.on_hover_text(said.ask_hint).clicked() {
                                asked = Some(Asked::Ask);
                            }
                        }
                        let button = widgets::icon_button_chosen(ui, Icon::SplitView, said.split, 26.0, bar.split);
                        if button.on_hover_text(said.split_hint).clicked() {
                            asked = Some(Asked::Split);
                        }
                        // A video of the lesson: where one can be made now.
                        let words = egui::RichText::new(said.video.video)
                            .font(theme::font(12.0, MEDIUM))
                            .color(colors.text);
                        let button = egui::Button::new(words)
                            .min_size(vec2(0.0, 26.0))
                            .corner_radius(CornerRadius::same(6));
                        let can = bar.video.can && bar.video.making.is_none();
                        let button = ui.add_enabled(can, button);
                        // It opens the shapes a video is made in, the one
                        // used last ticked: a shape chosen, the video is
                        // asked for in it.
                        egui::Popup::menu(&button).gap(4.0).show(|ui| {
                            ui.set_min_width(188.0);
                            for (shape, name) in crate::film::Shape::ALL.into_iter().zip(said.video.shapes) {
                                if widgets::menu_row(ui, name, None, Some(shape == bar.video.shape)).clicked() {
                                    asked = Some(Asked::Video(shape));
                                    ui.close();
                                }
                            }
                            // Under them, how the pointer goes in every
                            // one: a tick that stays as it's left.
                            ui.separator();
                            let cuts = widgets::menu_row(ui, said.video.quick_cuts, None, Some(bar.video.quick));
                            if cuts.on_hover_text(said.video.quick_cuts_hint).clicked() {
                                asked = Some(Asked::VideoCuts(!bar.video.quick));
                                ui.close();
                            }
                        });
                        button.on_hover_text(said.video.video_hint);
                    });
                });
                if videos(ui, &bar.video) {
                    asked = Some(Asked::VideoCancel);
                }
                if let Some(ask) = &bar.ask
                    && let Some(wanted) = asks(ui, ask, asking)
                {
                    asked = Some(wanted);
                }
            });
        });
    (asked, shown.response.rect)
}

/// The row at the bar's foot for the lesson's video: that one is being
/// made, how far it has come and how much longer it takes, with Cancel;
/// or what came of the last one. Whether Cancel was pressed.
fn videos(ui: &mut egui::Ui, video: &VideoBar) -> bool {
    let colors = theme::palette(ui.ctx());
    let said = words();
    if video.making.is_none() && video.said.is_none() {
        return false;
    }
    let mut cancelled = false;
    egui::Frame::new()
        .fill(colors.pressed_fill())
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = vec2(6.0, 5.0);
            let Some((share, left)) = &video.making else {
                if let Some((text, failed)) = &video.said {
                    let ink = if *failed { colors.warning } else { colors.text };
                    let words = egui::RichText::new(text).font(theme::font(13.0, MEDIUM)).color(ink);
                    ui.add(egui::Label::new(words).wrap().selectable(false));
                }
                return;
            };
            let mut told = format!("{} · {} %", said.teach.video.making, (share * 100.0).round() as u32);
            if let Some(left) = left {
                told = format!("{told} · {left}");
            }
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(13.0).color(colors.text_secondary));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let words = egui::RichText::new(said.cancel)
                        .font(theme::font(12.0, MEDIUM))
                        .color(colors.text);
                    let button = egui::Button::new(words).corner_radius(CornerRadius::same(6));
                    cancelled = ui.add(button).on_hover_text(said.teach.video.cancel_hint).clicked();
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        let words = egui::RichText::new(told)
                            .font(theme::font(13.0, MEDIUM))
                            .color(colors.text_secondary);
                        ui.add(egui::Label::new(words).truncate().selectable(false));
                    });
                });
            });
            // How far, as a line that fills.
            let (rail, _) = ui.allocate_exact_size(vec2(ui.available_width(), 3.0), Sense::hover());
            let done = Rect::from_min_size(rail.min, vec2(rail.width() * share.clamp(0.0, 1.0), rail.height()));
            ui.painter().rect_filled(rail, CornerRadius::same(2), colors.divider);
            ui.painter().rect_filled(done, CornerRadius::same(2), colors.accent);
        });
    cancelled
}

/// The band at the bar's foot for talking with the teacher: its answer
/// (or that it's thinking), the answers before to page back to, and the
/// field for a question.
fn asks(ui: &mut egui::Ui, ask: &AskBar, asking: &mut Asking) -> Option<Asked> {
    let colors = theme::palette(ui.ctx());
    let said = &words().teach;
    let shown = (asking.showing).and_then(|at| asking.answers.get(at).map(|answer| (at, answer.clone())));
    if !asking.open && !ask.thinking && shown.is_none() {
        return None;
    }
    let mut asked = None;
    egui::Frame::new()
        .fill(colors.pressed_fill())
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = vec2(6.0, 5.0);
            if ask.thinking {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(13.0).color(colors.text_secondary));
                    let words = egui::RichText::new(said.thinking)
                        .font(theme::font(13.0, MEDIUM))
                        .color(colors.text_secondary);
                    ui.add(egui::Label::new(words).selectable(false));
                });
            } else if let Some((at, (question, answer))) = &shown {
                let words = egui::RichText::new(answer)
                    .font(theme::font(14.5, MEDIUM))
                    .color(colors.text);
                ui.add(egui::Label::new(words).wrap().selectable(false))
                    .on_hover_text(question.as_str());
                let many = asking.answers.len();
                let latest = at + 1 == many;
                if (ask.go_on && latest) || many > 1 {
                    ui.horizontal(|ui| {
                        if ask.go_on && latest {
                            let go_on = egui::RichText::new(said.go_on)
                                .font(theme::font(13.0, MEDIUM))
                                .color(colors.accent);
                            let link = ui.add(egui::Label::new(go_on).selectable(false).sense(Sense::click()));
                            link.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, said.go_on));
                            if link.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if link.clicked() {
                                asked = Some(Asked::GoOn);
                            }
                        }
                        if many > 1 {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 2.0;
                                let later = at + 1 < many;
                                if widgets::icon_button_when(ui, Icon::NextColor, said.next_answer, 22.0, later)
                                    .clicked()
                                {
                                    asked = Some(Asked::Answer(at + 1));
                                }
                                let which = egui::RichText::new(format!("{}/{many}", at + 1))
                                    .font(theme::font(12.0, MEDIUM))
                                    .color(colors.text_secondary);
                                ui.add(egui::Label::new(which).selectable(false));
                                let earlier = *at > 0;
                                if widgets::icon_button_when(
                                    ui,
                                    Icon::PreviousColor,
                                    said.previous_answer,
                                    22.0,
                                    earlier,
                                )
                                .clicked()
                                {
                                    asked = Some(Asked::Answer(at.saturating_sub(1)));
                                }
                            });
                        }
                    });
                }
            }
            if !asking.open {
                return;
            }
            ui.horizontal(|ui| {
                let can_send = !asking.draft.trim().is_empty() && !ask.thinking;
                let wide = ui.available_width() - 34.0;
                let field = egui::TextEdit::singleline(&mut asking.draft)
                    .id(bar_id().with("a question"))
                    .font(theme::regular(13.0))
                    .text_color(colors.text)
                    .hint_text(egui::RichText::new(said.ask_field).color(colors.text_secondary))
                    .frame(egui::Frame::NONE)
                    .desired_width(wide)
                    .min_size(vec2(0.0, 26.0))
                    .align(Align2::LEFT_CENTER)
                    .show(ui)
                    .response
                    .response;
                let written = asking.draft.clone();
                field.widget_info(|| {
                    let mut told = egui::WidgetInfo::text_edit(true, &written, &written, said.ask_field);
                    told.label = Some(said.ask_field.to_string());
                    told
                });
                if std::mem::take(&mut asking.focus) {
                    field.request_focus();
                }
                let (entered, escaped) = ui.input(|input| {
                    (
                        input.key_pressed(egui::Key::Enter),
                        input.key_pressed(egui::Key::Escape),
                    )
                });
                if field.lost_focus() && entered {
                    // (Sent or not, the field keeps the keys.)
                    field.request_focus();
                    if can_send {
                        asked = Some(Asked::Send);
                    }
                } else if field.lost_focus() && escaped {
                    asked = Some(Asked::PutAway);
                }
                asking.typing = field.has_focus();
                // The round button that sends.
                let (round, send) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                send.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, can_send, said.send_to_teacher));
                let fill = if can_send { colors.accent } else { colors.divider };
                let ink = if can_send {
                    colors.on_accent
                } else {
                    colors.text_secondary
                };
                ui.painter().circle_filled(round.center(), 13.0, fill);
                crate::icons::paint(ui.painter(), Icon::Up, round.shrink(5.0), ink);
                if send.on_hover_text(said.send_to_teacher).clicked() && can_send {
                    asked = Some(Asked::Send);
                }
            });
        });
    asked
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pointer's way: longer the further and never over 2.2 s, off
    /// slowly and slowing onto its place, half way at half its time,
    /// bowed by the smaller of 11% of the way and 46, and straight for
    /// a drag or a short way.
    #[test]
    fn the_pointers_way_is_timed_eased_and_bowed() {
        assert!((travel(40.0) - 0.55).abs() < 0.02, "{}", travel(40.0));
        assert!((travel(900.0) - 1.3).abs() < 0.05, "{}", travel(900.0));
        assert_eq!(travel(1e9), 2.2);
        assert!((travel_dragging(40.0) - (travel(40.0) * 1.5 + 0.2)).abs() < 1e-6);
        assert_eq!(travel_dragging(1e9), 2.2);
        assert!(eased(0.1) < 0.02 && eased(0.9) > 0.98);
        assert!((eased(0.5) - 0.5).abs() < 1e-6);
        assert_eq!((eased(0.0), eased(1.0), eased(2.0)), (0.0, 1.0, 1.0));
        let (from, to) = (pos2(0.0, 0.0), pos2(200.0, 0.0));
        assert!((along(from, to, 0.5, false).y.abs() - 22.0).abs() < 1e-3);
        assert_eq!(along(from, to, 0.5, true), pos2(100.0, 0.0));
        assert_eq!(along(from, pos2(20.0, 0.0), 0.5, false), pos2(10.0, 0.0));
        let far = pos2(1000.0, 0.0);
        assert!((along(from, far, 0.5, false).y.abs() - 46.0).abs() < 1e-3);
        assert_eq!(
            (along(from, to, 0.0, false), along(from, to, 1.0, false).x),
            (from, 200.0)
        );
    }

    #[test]
    fn a_speed_is_one_of_the_seven_and_goes_round() {
        assert_eq!(
            (snapped(0.9), snapped(3.2), snapped(100.0), snapped(0.0)),
            (1.0, 4.0, 8.0, 0.5)
        );
        assert_eq!((next_speed(1.0), next_speed(8.0), next_speed(0.5)), (1.5, 0.5, 0.75));
        assert_eq!(
            (speed_said(1.0), speed_said(0.75)),
            ("1×".to_string(), "0.75×".to_string())
        );
    }

    #[test]
    fn a_note_is_left_up_as_long_as_it_takes_to_read() {
        assert!((reading("Twenty letters long.", false) - 2.1).abs() < 1e-5);
        assert!((reading("Twenty letters long.", true) - 2.9).abs() < 1e-5);
        assert_eq!(reading(&"long ".repeat(100), false), 9.0);
    }

    fn node(id: u64, kind: Kind, name: &str, at: (f32, f32)) -> Node {
        Node {
            id,
            kind: Some(kind),
            name: name.to_string(),
            value: String::new(),
            rect: Rect::from_min_size(pos2(at.0, at.1), vec2(40.0, 20.0)),
            disabled: false,
            on: None,
            within: Vec::new(),
            field: kind == Kind::Field,
            range: None,
        }
    }

    /// A control is found by the name the window has for it: a button
    /// before a field before words, a slider only when asked for as
    /// one, one that can be pressed before one that can't, one in the
    /// open before one that's covered, the row of an open menu first;
    /// a name that goes on with a colon or in brackets where none is
    /// just the name; a number's box by its row's name; and what isn't
    /// there told with the names nearest and the names there are.
    #[test]
    fn a_control_is_found_by_its_name_the_likeliest_first() {
        let mut nodes = vec![
            node(1, Kind::Text, "Width", (0.0, 0.0)),
            node(2, Kind::Field, "", (60.0, 0.0)),
            node(3, Kind::Slider, "Angle", (0.0, 40.0)),
            node(4, Kind::Text, "Angle", (0.0, 80.0)),
            node(5, Kind::Button, "Red (800)", (0.0, 120.0)),
            node(6, Kind::Button, "Fill", (0.0, 160.0)),
            node(7, Kind::Button, "Fill", (200.0, 160.0)),
            node(8, Kind::Field, "Fill", (0.0, 200.0)),
        ];
        nodes[6].disabled = true;
        let nothing: &dyn Fn(&Node) -> bool = &|_| false;
        let look = |name: &str, kind: Option<Kind>, covered: &dyn Fn(&Node) -> bool, popup: &dyn Fn(&Node) -> bool| {
            let sought = Sought {
                name,
                kind,
                also: &[],
                within: None,
                owner: None,
                outside: &[],
            };
            find(&nodes, &sought, covered, popup).map(|node| node.id)
        };
        assert_eq!(look("width", Some(Kind::Field), nothing, nothing).unwrap(), 2);
        assert_eq!(look("Angle", None, nothing, nothing).unwrap(), 4);
        assert_eq!(look("Angle", Some(Kind::Slider), nothing, nothing).unwrap(), 3);
        assert_eq!(look("red", None, nothing, nothing).unwrap(), 5);
        assert_eq!(look("Fill", None, nothing, nothing).unwrap(), 6);
        assert_eq!(look("Fill:", Some(Kind::Field), nothing, nothing).unwrap(), 8);
        // Covered, the one that can't be pressed comes before it (and
        // the field in the open before both); and a menu's row first.
        assert_eq!(look("Fill", None, &|node| node.id == 6, nothing).unwrap(), 8);
        assert_eq!(look("Fill", None, &|node| node.id != 7, nothing).unwrap(), 7);
        assert_eq!(look("Fill", None, nothing, &|node| node.id == 8).unwrap(), 8);
        // As another kind; and not there at all.
        let missing = look("Red", Some(Kind::Slider), nothing, nothing).unwrap_err();
        assert_eq!(missing.as_kind, Some(Kind::Button));
        let missing = look("Fil", None, nothing, nothing).unwrap_err();
        assert_eq!(missing.near, ["Fill"]);
        assert_eq!(missing.there, ["Angle", "Red (800)", "Fill"]);
        // Within a part of the window alone.
        let sought = Sought {
            name: "Fill",
            kind: None,
            also: &[],
            within: Some(Rect::from_min_size(pos2(190.0, 150.0), vec2(100.0, 100.0))),
            owner: None,
            outside: &[],
        };
        assert_eq!(find(&nodes, &sought, nothing, nothing).unwrap().id, 7);
    }
}
