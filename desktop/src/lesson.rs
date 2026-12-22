//! A lesson's form: what an agent hands the `teach` tool, read into
//! steps the teacher can carry out, or refused in words the agent can
//! act on.
//!
//! A lesson is steps, each a sentence and the things a hand does while
//! it's read: take a tool, choose a menu's command, show a panel, click,
//! drag, type, press a key, point, zoom, choose a thread. Everything is named as the
//! window names it (a tool by its name in the tools' bar, a control by
//! what it's called on the screen, an object by its name in the Layers
//! panel), and what's wrong with a lesson is said before any of it is
//! shown, by the number of its step and of the step's action.
//!
//! A lesson stays within the design it's given in: a command that asks
//! for a file or writes one, prints, sends to a machine, or goes
//! anywhere else, isn't a lesson's (see [`Command::in_a_lesson`]).

use crate::app::{Command, MenuRow, menus_in, undo_keys};
use crate::panels::Panel;
use crate::tools::{PLACES, Tool};
use crate::words::{Language, Words, words};
use broidy_engine::model::Design;
use eframe::egui::{Key, Modifiers};
use serde_json::Value;
use std::path::PathBuf;

/// How many steps one call may give, how many things a step may do,
/// how many steps a lesson holds however many calls it's given in, and
/// how many places a drag may go through on its way.
pub const MOST_STEPS_A_CALL: usize = 40;
pub const MOST_ACTIONS: usize = 30;
pub const MOST_STEPS: usize = 50;
pub const MOST_VIA: usize = 60;

/// How wide a zoom on a spot shows, mm, where it isn't said.
const ZOOM_ACROSS: f64 = 10.0;

/// The ten things an action is one of.
const VERBS: [&str; 10] = [
    "tool", "menu", "panel", "click", "drag", "type", "key", "point", "zoom", "thread",
];

/// What a lesson is read against: the design in front, for the names
/// its steps use; and whether its steps join a lesson that's playing,
/// whose earlier steps may make what these name.
pub struct Window<'a> {
    pub design: &'a Design,
    pub joining: bool,
    /// The pictures that have been read (see [`crate::drawing`]), by
    /// their files' whole paths: what a click on Reference Image… may
    /// lay, with `file`.
    pub pictures: &'a [PathBuf],
    /// The steps are the app's own writing: a picture's plan made
    /// steps, a lesson it kept, or what a rehearsing copy is handed.
    /// They may be as many as a lesson holds, and keep the mark of the
    /// part of a picture they draw.
    pub own: bool,
}

/// The mark on a step the app made of a picture's plan (see
/// [`crate::drawing`]): which part it draws, and what that part is to
/// come out as once its last step is through.
#[derive(Clone, Debug, PartialEq)]
pub struct PartMark {
    /// The plan it's a step of, and where it comes in it, from 0.
    pub plan: String,
    pub k: usize,
    /// The part's number: 0, for the step that lays the picture.
    pub n: usize,
    /// The first step of its part, and the last.
    pub first: bool,
    pub last: bool,
    /// How the part is drawn: "rectangle", "ellipse", "path" or "line".
    pub draw: String,
    /// The box of what's drawn, mm: left, top, right, bottom.
    pub bounds: Option<[f64; 4]>,
    /// How many points a path or a line is drawn through.
    pub points: usize,
}

impl PartMark {
    fn read(step: &Value) -> Option<PartMark> {
        let mark = step.get("part")?.as_object()?;
        let whole = |name: &str| mark.get(name).and_then(Value::as_u64).map(|n| n as usize);
        let flag = |name: &str| mark.get(name).and_then(Value::as_bool).unwrap_or(false);
        let bounds = mark.get("box_mm").and_then(Value::as_array).and_then(|b| {
            let b: Vec<f64> = b.iter().filter_map(Value::as_f64).collect();
            <[f64; 4]>::try_from(b).ok()
        });
        Some(PartMark {
            plan: mark.get("plan")?.as_str()?.to_string(),
            k: whole("k")?,
            n: whole("n")?,
            first: flag("first"),
            last: flag("last"),
            draw: (mark.get("draw").and_then(Value::as_str))
                .unwrap_or_default()
                .to_string(),
            bounds,
            points: whole("points").unwrap_or(0),
        })
    }
}

/// What a call asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Call {
    /// The open lesson closed.
    Stop,
    /// Steps: a lesson, or more of one.
    Steps(Given),
    /// The lesson drafted last, shown as it was drafted.
    ShowDraft,
}

/// The steps a call gives.
#[derive(Clone, Debug, PartialEq)]
pub struct Given {
    pub title: Option<String>,
    /// What a video of the lesson opens on, where that's another thing
    /// than its title.
    pub video_title: Option<String>,
    pub steps: Vec<Step>,
    /// More steps follow in another call.
    pub more: bool,
    /// The steps take the place of the open lesson's from this one on
    /// (counted from 1). (What's no whole number is 0: no step.)
    pub from: Option<usize>,
    /// The lesson is tried out of sight, and nothing of it is shown
    /// until it's asked for.
    pub draft: bool,
    /// The lesson is shown in Split from its first step: on a copy of
    /// the design beside the person's own, which it leaves as it is.
    pub practice: bool,
}

/// One sentence, and what's done while it's read.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub say: String,
    pub actions: Vec<Action>,
    /// The step exactly as the agent gave it: what a lesson that's
    /// kept keeps, and what the teacher is told its lesson has.
    pub given: Value,
    /// The part of a picture it draws, where it's a step of a picture's
    /// plan.
    pub part: Option<PartMark>,
}

/// One thing a hand does.
#[derive(Clone, Debug, PartialEq)]
pub struct Action {
    pub does: Does,
    /// The note shown beside what it uses.
    pub tip: Option<String>,
    /// What's held for it.
    pub held: Held,
}

/// The modifiers held for a click, a drag or a key: `cmd` is Command
/// on a Mac and Ctrl elsewhere.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub shift: bool,
    pub alt: bool,
    pub cmd: bool,
}

impl Held {
    pub fn modifiers(self) -> Modifiers {
        let mut held = Modifiers::NONE;
        if self.shift {
            held = held.plus(Modifiers::SHIFT);
        }
        if self.alt {
            held = held.plus(Modifiers::ALT);
        }
        if self.cmd {
            held = held.plus(Modifiers::COMMAND);
        }
        held
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Does {
    /// Takes a tool by pressing its button.
    Tool(Tool),
    /// Opens the menus along a path, as the screen names them, and
    /// chooses the command it ends at; with none, the menu is left
    /// open. `file`: what Import takes in place of the system's dialog.
    Menu {
        path: Vec<String>,
        command: Option<Command>,
        file: Option<PathBuf>,
    },
    /// Brings a panel into view and points at its head.
    Panel(Panel),
    Click {
        at: Place,
        double: bool,
        right: bool,
        /// The picture Reference Image… lays in place of the system's
        /// dialog: one that's been read, by its file's path.
        file: Option<PathBuf>,
    },
    /// Pressed at `from`, moved through each of `via`, let go at `to`.
    Drag {
        from: Place,
        via: Vec<Place>,
        to: Place,
    },
    /// Typed into the field just clicked, in place of what it held.
    Type {
        text: String,
        enter: bool,
    },
    /// A key pressed, with what's held for it.
    Key {
        key: Key,
    },
    /// A command's own keys: said, and the command run.
    Shortcut {
        command: Command,
        /// The keys as they're said: "Cmd+Shift+G".
        keys: String,
        file: Option<PathBuf>,
    },
    /// The pointer moved there to rest, pressing nothing.
    Point(Place),
    Zoom(ZoomTo),
    /// A thread chosen from the threads' own button, as a hand does it:
    /// by a color ("#1f7a2e": the nearest the chart in use has), or by
    /// what the thread goes by there, its name or its number. Which
    /// thread that is is found when its step comes, in the chart the
    /// person then has (see [`crate::threads::meant`]).
    Thread(String),
}

/// Where on the screen a step means.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// A control, by the name the window has for it: `at` is how far
    /// across and down it, each from 0 to 1 (how far along a slider),
    /// its middle where it isn't said.
    Control {
        label: String,
        panel: Option<Panel>,
        kind: Option<Kind>,
        at: Option<(f64, f64)>,
    },
    /// An object on the cloth: `at` is how far across and down its
    /// bounds, each from 0 to 1.
    Object { which: Which, at: Option<(f64, f64)> },
    /// A spot of the cloth, mm from the hoop's middle.
    Mm(f64, f64),
    /// An object's row in the Layers panel.
    Layer(String),
}

/// An object by its name, or by where it comes in the design, from 0.
#[derive(Clone, Debug, PartialEq)]
pub enum Which {
    Name(String),
    Index(usize),
}

/// What kind of control a place means, where its name alone isn't
/// enough.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Button,
    Field,
    Slider,
    Checkbox,
    MenuItem,
    Tab,
    Row,
    Text,
}

impl Kind {
    pub const ALL: [(Kind, &'static str); 8] = [
        (Kind::Button, "button"),
        (Kind::Field, "field"),
        (Kind::Slider, "slider"),
        (Kind::Checkbox, "checkbox"),
        (Kind::MenuItem, "menu item"),
        (Kind::Tab, "tab"),
        (Kind::Row, "row"),
        (Kind::Text, "text"),
    ];

    pub fn name(self) -> &'static str {
        (Kind::ALL.iter())
            .find(|(kind, _)| *kind == self)
            .map_or("", |(_, name)| name)
    }

    fn named(said: &str) -> Option<Kind> {
        let said = plain(said);
        if let Some((kind, _)) = Kind::ALL.iter().find(|(_, name)| *name == said) {
            return Some(*kind);
        }
        Some(match said.as_str() {
            "drop-down" | "dropdown" | "menu" | "combo box" | "radio" | "link" => Kind::Button,
            "number" | "box" | "input" => Kind::Field,
            "switch" => Kind::Checkbox,
            "option" | "choice" => Kind::MenuItem,
            "label" => Kind::Text,
            _ => return None,
        })
    }
}

/// What a zoom draws the view in or out on.
#[derive(Clone, Debug, PartialEq)]
pub enum ZoomTo {
    /// An object, to half the cloth's smaller side.
    Object(Which),
    /// A spot, with so many mm across the cloth's smaller side.
    Spot { mm: (f64, f64), across: f64 },
}

/// A name as it's compared: in small letters, without the dots or the
/// colon a control's name may end in.
pub fn plain(name: &str) -> String {
    let name = name.trim().to_lowercase();
    let name = name.trim_end_matches('…').trim_end_matches("...").trim_end_matches(':');
    name.trim().to_string()
}

/// Every tool, in the order the bar has them.
pub fn all_tools() -> impl Iterator<Item = Tool> {
    PLACES.iter().flat_map(|place| place.iter().copied())
}

/// The tool called this, in these words or in English: as the bar
/// names it, "tool" after it or not, a stitch's by its name alone
/// ("Fill" for Fill stitch); and the shape tools by what their shapes
/// are called besides.
pub fn tool_named(said: &str, spoken: &Words) -> Option<Tool> {
    let said = plain(said);
    let said = said.strip_suffix(" tool").unwrap_or(&said).trim();
    let english = Language::English.words();
    let named = |fits: &dyn Fn(&str) -> bool| {
        all_tools().find(|tool| [spoken, english].iter().any(|words| fits(&plain(tool.name_in(words)))))
    };
    let found = named(&|name| name == said).or_else(|| named(&|name| name.strip_suffix(" stitch") == Some(said)));
    found.or(match said {
        "rect" | "square" => Some(Tool::Rectangle),
        "circle" | "oval" => Some(Tool::Ellipse),
        _ => None,
    })
}

/// A panel's title in these words.
pub fn panel_title(panel: Panel, said: &Words) -> &'static str {
    match panel {
        Panel::Layers => said.layers,
        Panel::Sequence => said.sequence,
        Panel::Stitch => said.stitch_panel,
        Panel::Lettering => said.lettering_panel,
        Panel::Transform => said.transform_panel,
        Panel::Path => said.path_panel,
        Panel::Document => said.document_panel,
        Panel::Assistant => said.assistant.panel,
    }
}

/// The panel called this, in these words or in English, "panel" after
/// it or not.
pub fn panel_named(said: &str, spoken: &Words) -> Option<Panel> {
    let said = plain(said);
    let said = said.strip_suffix(" panel").unwrap_or(&said).trim();
    let english = Language::English.words();
    (Panel::ALL.into_iter()).find(|panel| {
        [spoken, english]
            .iter()
            .any(|words| plain(panel_title(*panel, words)) == said)
    })
}

/// Why a lesson doesn't do something that reaches outside the design.
fn outside(what: &str) -> String {
    format!(
        "{what} reaches outside the design, and a lesson never does: it asks for no file and writes none, \
         doesn't print, send to a machine, go to another design, or touch the clipboard, the app's settings, \
         its update, its extensions or the Agent panel. Point at it and say what it does instead \
         (`point`, with a `tip`), or tell the person to do it themselves."
    )
}

/// The command a path of the menus ends at, in the words given: the
/// path as the screen has it, and the row it ends at.
fn along<'a>(menus: &'a [MenuRow], path: &[String]) -> Option<(Vec<String>, &'a MenuRow)> {
    let (mut rows, mut shown, mut at) = (menus, Vec::new(), None);
    for level in path {
        let row = rows.iter().find(|row| plain(&row.name) == *level)?;
        shown.push(row.name.clone());
        (rows, at) = (&row.rows, Some(row));
    }
    at.map(|row| (shown, row))
}

/// The keys of a shortcut, as the menus' table has them, against what
/// a lesson gave.
fn command_of(keys: Modifiers, key: Key) -> Option<Command> {
    fn find(rows: &[MenuRow], held: Modifiers, key: Key) -> Option<Command> {
        rows.iter().find_map(|row| match (&row.keys, &row.command) {
            (Some(keys), Some(command)) if keys.logical_key == key && keys.modifiers == held => Some(command.clone()),
            _ => find(&row.rows, held, key),
        })
    }
    (undo_keys().into_iter())
        .find(|(shortcut, _)| shortcut.logical_key == key && shortcut.modifiers == keys)
        .map(|(_, command)| command)
        .or_else(|| find(&menus_in(Language::English.words()), keys, key))
}

/// The key a name means.
fn key_named(name: &str) -> Option<Key> {
    let said = name.trim().to_lowercase();
    Some(match said.as_str() {
        "enter" | "return" => Key::Enter,
        "escape" | "esc" => Key::Escape,
        "backspace" => Key::Backspace,
        "delete" | "del" => Key::Delete,
        "tab" => Key::Tab,
        "space" | "spacebar" => Key::Space,
        "up" | "arrowup" | "up arrow" => Key::ArrowUp,
        "down" | "arrowdown" | "down arrow" => Key::ArrowDown,
        "left" | "arrowleft" | "left arrow" => Key::ArrowLeft,
        "right" | "arrowright" | "right arrow" => Key::ArrowRight,
        "pgup" | "pageup" | "page up" => Key::PageUp,
        "pgdn" | "pagedown" | "page down" => Key::PageDown,
        "plus" | "+" => Key::Plus,
        "minus" | "-" => Key::Minus,
        "," | "comma" => Key::Comma,
        ";" | "semicolon" => Key::Semicolon,
        one if one.chars().count() == 1 && one.chars().all(|c| c.is_ascii_alphanumeric()) => {
            return Key::from_name(&one.to_uppercase());
        }
        _ => return None,
    })
}

const KEYS_TAKEN: &str = "Enter (Return), Escape (Esc), Backspace, Delete (Del), Tab, Space, Up, Down, Left, Right, \
PgUp, PgDn, Plus, Minus, a letter or a digit; before it, joined by + or -, any of Cmd (Command, Ctrl, Control, \
Meta, Super, Win, Mod: the one that's Command on a Mac and Ctrl elsewhere), Shift, Alt (Option, Opt), \
or the Mac's signs for them (⌘ ⇧ ⌥ ⌃)";

/// A key as it's written: the key, and what's held with it.
fn keys_written(written: &str) -> Result<(Key, Held), String> {
    let wrong = |what: &str| format!("`key` \"{written}\" has {what}. A key is one of: {KEYS_TAKEN}.");
    let mut held = Held::default();
    let mut rest = written.trim();
    // The Mac's signs, set against the key.
    while let Some(sign) = rest.chars().next() {
        match sign {
            '⌘' | '⌃' => held.cmd = true,
            '⇧' => held.shift = true,
            '⌥' => held.alt = true,
            _ => break,
        }
        rest = rest[sign.len_utf8()..].trim_start();
    }
    // Words, joined by + or - (one that ends it is the key itself).
    let letters: Vec<char> = rest.chars().collect();
    let (mut cut, mut word) = (Vec::new(), String::new());
    for (place, letter) in letters.iter().enumerate() {
        let joins = matches!(letter, '+' | '-') && !word.trim().is_empty() && place + 1 < letters.len();
        if joins {
            cut.push(std::mem::take(&mut word));
        } else {
            word.push(*letter);
        }
    }
    cut.push(word);
    let parts: Vec<&str> = cut.iter().map(|part| part.trim()).collect();
    let Some((key, modifiers)) = parts.split_last() else {
        return Err(wrong("no key"));
    };
    for modifier in modifiers {
        match modifier.to_lowercase().as_str() {
            "cmd" | "command" | "ctrl" | "control" | "meta" | "super" | "win" | "mod" => held.cmd = true,
            "shift" => held.shift = true,
            "alt" | "option" | "opt" => held.alt = true,
            other => return Err(wrong(&format!("no modifier called \"{other}\""))),
        }
    }
    let key = key_named(key).ok_or_else(|| wrong(&format!("no key called \"{key}\"")))?;
    Ok((key, held))
}

/// The keys as they're said back: "Cmd+Shift+G".
fn keys_said(key: Key, held: Held) -> String {
    let mut said = String::new();
    for (on, name) in [(held.cmd, "Cmd+"), (held.shift, "Shift+"), (held.alt, "Alt+")] {
        if on {
            said += name;
        }
    }
    said + key.name()
}

/// What reads a lesson: the design, the words the window speaks, and
/// where in the lesson it is, for what's wrong to be said there.
struct Reader<'a> {
    design: &'a Design,
    spoken: &'static Words,
    menus: Vec<MenuRow>,
    english: Vec<MenuRow>,
    pictures: &'a [PathBuf],
}

impl Reader<'_> {
    fn which(&self, value: &Value, of: &str) -> Result<Which, String> {
        match value {
            Value::String(name) if !name.trim().is_empty() => Ok(Which::Name(name.trim().to_string())),
            Value::Number(index) => (index.as_u64())
                .map(|index| Which::Index(index as usize))
                .ok_or_else(|| format!("`{of}` is a name or a whole number from 0: an object's place in the design.")),
            _ => Err(format!(
                "`{of}` is a name or a whole number from 0: the object's name as get_design gives it, or its place in the design."
            )),
        }
    }

    fn pair(&self, value: &Value, of: &str) -> Result<(f64, f64), String> {
        let pair = value.as_array().filter(|pair| pair.len() == 2);
        match pair.map(|pair| (pair[0].as_f64(), pair[1].as_f64())) {
            Some((Some(x), Some(y))) => Ok((x, y)),
            _ => Err(format!("`{of}` is a pair of numbers: [x, y].")),
        }
    }

    fn panel(&self, said: &str) -> Result<Panel, String> {
        let Some(panel) = panel_named(said, self.spoken) else {
            let there: Vec<&str> = (Panel::ALL.iter())
                .filter(|panel| **panel != Panel::Assistant)
                .map(|panel| panel_title(*panel, self.spoken))
                .collect();
            return Err(format!(
                "There's no panel called \"{said}\". The panels: {}.",
                there.join(", ")
            ));
        };
        if panel == Panel::Assistant {
            return Err(format!(
                "The {} panel is the agent's own, and isn't part of a lesson: a lesson neither shows it nor presses anything in it.",
                panel_title(panel, self.spoken)
            ));
        }
        Ok(panel)
    }

    fn place(&self, value: &Value) -> Result<Place, String> {
        const FORMS: &str = "A place is one of: a control's name as the screen has it (\"Undo\"); \
{\"label\": name, \"panel\": a panel's name, \"kind\": a kind of control, \"at\": [across, down] of the control, \
each 0 to 1}, the last three where they're needed; \
{\"object\": an object's name or its place in the design from 0, \"at\": [across, down] of its bounds, each 0 to 1}; \
{\"mm\": [x, y]} on the cloth, from the hoop's middle; {\"layer\": an object's name}, its row in the Layers panel.";
        match value {
            Value::String(label) if !label.trim().is_empty() => Ok(Place::Control {
                label: label.trim().to_string(),
                panel: None,
                kind: None,
                at: None,
            }),
            Value::Object(place) => {
                if place.contains_key("connection") {
                    return Err(format!(
                        "A `connection` isn't a place here: Broidy has no thread connections to take hold of on the cloth \
                         (what the thread does after an object is set in the Sequence panel). {FORMS}"
                    ));
                }
                if let Some(label) = place.get("label") {
                    let label = label.as_str().map(str::trim).filter(|label| !label.is_empty());
                    let label = label.ok_or("`label` is a control's name, as the screen has it.")?;
                    let panel = match place.get("panel") {
                        None | Some(Value::Null) => None,
                        Some(Value::String(panel)) => Some(self.panel(panel)?),
                        Some(_) => return Err("`panel` is a panel's name.".into()),
                    };
                    let kind = match place.get("kind") {
                        None | Some(Value::Null) => None,
                        Some(kind) => {
                            let said = kind.as_str().unwrap_or_default();
                            let kinds: Vec<&str> = Kind::ALL.iter().map(|(_, name)| *name).collect();
                            Some(Kind::named(said).ok_or_else(|| {
                                format!(
                                    "There's no kind of control called \"{said}\". The kinds: {}.",
                                    kinds.join(", ")
                                )
                            })?)
                        }
                    };
                    let at = match place.get("at") {
                        None | Some(Value::Null) => None,
                        Some(at) => Some(self.pair(at, "at")?),
                    };
                    if at.is_some_and(|(across, down)| !(0.0..=1.0).contains(&across) || !(0.0..=1.0).contains(&down)) {
                        return Err(
                            "A control's `at` is [across, down] of the control itself, each 0 to 1: \
                                    [1, 0.5] is the far end of a slider."
                                .into(),
                        );
                    }
                    return Ok(Place::Control {
                        label: label.to_string(),
                        panel,
                        kind,
                        at,
                    });
                }
                if let Some(object) = place.get("object") {
                    let which = self.which(object, "object")?;
                    let at = match place.get("at") {
                        None | Some(Value::Null) => None,
                        Some(at) => Some(self.pair(at, "at")?),
                    };
                    return Ok(Place::Object { which, at });
                }
                if let Some(mm) = place.get("mm") {
                    let (x, y) = self.pair(mm, "mm")?;
                    return Ok(Place::Mm(x, y));
                }
                if let Some(layer) = place.get("layer") {
                    let name = layer.as_str().map(str::trim).filter(|name| !name.is_empty());
                    return Ok(Place::Layer(
                        name.ok_or("`layer` is an object's name, as get_design gives it.")?
                            .to_string(),
                    ));
                }
                Err(FORMS.to_string())
            }
            _ => Err(FORMS.to_string()),
        }
    }

    fn file(
        &self,
        action: &serde_json::Map<String, Value>,
        command: Option<&Command>,
    ) -> Result<Option<PathBuf>, String> {
        let Some(file) = action.get("file").filter(|file| !file.is_null()) else {
            return Ok(None);
        };
        if command != Some(&Command::Import) {
            return Err(
                "`file` goes with File › Import… alone (by its menu or its keys): the file that command adds to the design, \
                 taken in place of the system's dialog."
                    .into(),
            );
        }
        let path = PathBuf::from(file.as_str().ok_or("`file` is a file's whole path.")?);
        if !path.is_absolute() || !path.is_file() {
            return Err(format!(
                "There's no file at {}: `file` is the whole path of a file that's there.",
                path.display()
            ));
        }
        Ok(Some(path))
    }

    /// The picture a click lays, where it has `file`: on the Layers
    /// panel's Reference Image… alone, and a picture that's been read.
    /// (Nothing is read here: the picture is held in memory.)
    fn picture(&self, action: &serde_json::Map<String, Value>, at: &Place) -> Result<Option<PathBuf>, String> {
        let Some(file) = action.get("file").filter(|file| !file.is_null()) else {
            return Ok(None);
        };
        let plain = |name: &str| {
            let name = name.trim().trim_end_matches('…').trim_end_matches("...");
            name.trim().to_lowercase()
        };
        let row = Language::English.words().reference_image;
        let on_row = match at {
            Place::Control { label, .. } => {
                plain(label) == plain(self.spoken.reference_image) || plain(label) == plain(row)
            }
            _ => false,
        };
        if !on_row {
            return Err(format!(
                "`file` goes with a click on {} alone (in the list the Layers panel's {} opens): the picture that row lays \
                 on the design to draw over, taken in place of the system's dialog. (And with File › Import…, by its menu.)",
                self.spoken.reference_image, self.spoken.add
            ));
        }
        let path = PathBuf::from(file.as_str().ok_or("`file` is a picture's whole path.")?);
        if !self.pictures.contains(&path) {
            return Err(format!(
                "{} isn't a picture that's been read: call reference_shapes with its `path` first, which reads it (and \
                 says where it will lie and what's in it), then give `file` exactly as it answers `picture`.",
                path.display()
            ));
        }
        Ok(Some(path))
    }

    /// A command a lesson was asked to run, by `what` it was asked as:
    /// allowed, or why it isn't.
    fn allowed(&self, command: &Command, what: &str, file: bool) -> Result<(), String> {
        if command.in_a_lesson() || (*command == Command::Import && file) {
            return Ok(());
        }
        if *command == Command::Import {
            return Err(format!(
                "{} With `file` beside it (the whole path of the file to add), Import… adds that file to the design and asks nothing.",
                outside(what)
            ));
        }
        Err(outside(what))
    }

    fn menu(&self, action: &serde_json::Map<String, Value>, said: &str) -> Result<Does, String> {
        let path: Vec<String> = said.split(['›', '>']).map(plain).collect();
        let found = along(&self.menus, &path).or_else(|| along(&self.english, &path));
        let Some((_, row)) = found else {
            return Err(format!(
                "There's no menu or command at \"{said}\". A path starts at a menu in the menu bar and names each level, \
                 with › between: \"View › Zoom to Fit\". gui_guide's `menus` topic lists them all."
            ));
        };
        // (As the screen has it, whichever words it was asked in.)
        let shown = along(&self.menus, &path)
            .map(|(shown, _)| shown)
            .or_else(|| {
                // Asked in English where the window speaks another
                // language: the same rows, by their place.
                let mut places = Vec::new();
                let mut rows = &self.english;
                for level in &path {
                    let place = rows.iter().position(|row| plain(&row.name) == *level)?;
                    places.push(place);
                    rows = &rows[place].rows;
                }
                let (mut rows, mut shown) = (&self.menus, Vec::new());
                for place in places {
                    let row = rows.get(place)?;
                    shown.push(row.name.clone());
                    rows = &row.rows;
                }
                Some(shown)
            })
            .unwrap_or_default();
        let what = format!("\"{}\"", shown.join(" › "));
        // (What isn't a lesson's is said first: a file given to Open
        // is refused for Open's sake, not the file's.)
        if let Some(command) = row.command.as_ref().filter(|command| **command != Command::Import) {
            self.allowed(command, &what, false)?;
        }
        let file = self.file(action, row.command.as_ref())?;
        match &row.command {
            Some(command) => self.allowed(command, &what, file.is_some())?,
            // A menu left open: one whose rows are a lesson's at all.
            None => {
                let any = |rows: &[MenuRow]| {
                    rows.iter()
                        .any(|row| row.command.as_ref().is_some_and(Command::in_a_lesson))
                };
                if !any(&row.rows) {
                    return Err(outside(&format!("Everything in {what}")));
                }
            }
        }
        Ok(Does::Menu {
            path: shown,
            command: row.command.clone(),
            file,
        })
    }

    fn zoom(&self, value: &Value) -> Result<ZoomTo, String> {
        const FORMS: &str = "`zoom` is {\"object\": an object's name or its place in the design} \
or {\"mm\": [x, y], \"across_mm\": how many mm are to show across the cloth (10 where it isn't said)}.";
        let Some(zoom) = value.as_object() else {
            return Err(FORMS.into());
        };
        if let Some(object) = zoom.get("object") {
            return Ok(ZoomTo::Object(self.which(object, "object")?));
        }
        let Some(mm) = zoom.get("mm") else {
            return Err(FORMS.into());
        };
        let mm = self.pair(mm, "mm")?;
        let across = match zoom.get("across_mm") {
            None | Some(Value::Null) => ZOOM_ACROSS,
            Some(across) => (across.as_f64().filter(|across| *across > 0.0))
                .ok_or("`across_mm` is a number above 0: how many mm are to show across the cloth.")?,
        };
        Ok(ZoomTo::Spot { mm, across })
    }

    fn action(&self, value: &Value) -> Result<Action, String> {
        let Some(action) = value.as_object() else {
            return Err(format!(
                "An action is an object with one of {} and what it takes.",
                VERBS.join(", ")
            ));
        };
        let verbs: Vec<&str> = (VERBS.into_iter()).filter(|verb| action.contains_key(*verb)).collect();
        let verb = match verbs.as_slice() {
            [verb] => *verb,
            [] => {
                return Err(format!(
                    "An action does one thing: it has one of {}. This one has none of them.",
                    VERBS.join(", ")
                ));
            }
            several => {
                let has: Vec<String> = several.iter().map(|verb| format!("`{verb}`")).collect();
                return Err(format!(
                    "An action does one thing: it has one of {}. This one has {}: make an action of each.",
                    VERBS.join(", "),
                    has.join(" and ")
                ));
            }
        };
        let flag = |name: &str| -> Result<bool, String> {
            match action.get(name) {
                None | Some(Value::Null) => Ok(false),
                Some(value) => value.as_bool().ok_or_else(|| format!("`{name}` is true or false.")),
            }
        };
        let mut held = Held {
            shift: flag("shift")?,
            alt: flag("alt")?,
            cmd: flag("cmd")?,
        };
        let tip = match action.get("tip") {
            None | Some(Value::Null) => None,
            Some(tip) => {
                let tip = tip.as_str().ok_or("`tip` is the note's words.")?.trim();
                (!tip.is_empty()).then(|| tip.to_string())
            }
        };
        let given = &action[verb];
        let text =
            |of: &str| -> Result<&str, String> { given.as_str().ok_or_else(|| format!("`{verb}` is {of}, as text.")) };
        let does = match verb {
            "tool" => {
                let said = text("a tool's name")?;
                let tool = tool_named(said, self.spoken).ok_or_else(|| {
                    let there: Vec<&str> = all_tools().map(|tool| tool.name_in(self.spoken)).collect();
                    format!(
                        "There's no tool called \"{said}\". The tools: {}. (A rectangle, a square, an ellipse, a circle or an oval \
                         asked for by name takes its tool.)",
                        there.join(", ")
                    )
                })?;
                Does::Tool(tool)
            }
            "menu" => self.menu(action, text("a path of the menus")?)?,
            "panel" => Does::Panel(self.panel(text("a panel's name")?)?),
            "click" => {
                let at = self.place(given)?;
                Does::Click {
                    file: self.picture(action, &at)?,
                    at,
                    double: flag("double")?,
                    right: flag("right")?,
                }
            }
            "point" => Does::Point(self.place(given)?),
            "drag" => {
                let ends = given
                    .as_object()
                    .map(|drag| (drag.get("from"), drag.get("to"), drag.get("via")));
                let Some((Some(from), Some(to), via)) = ends else {
                    return Err(
                        "A `drag` has both `from` and `to`, each a place; and, between them, `via`, a list of places."
                            .into(),
                    );
                };
                let via = match via {
                    None | Some(Value::Null) => Vec::new(),
                    Some(Value::Array(via)) if via.len() <= MOST_VIA => {
                        via.iter().map(|place| self.place(place)).collect::<Result<_, _>>()?
                    }
                    Some(Value::Array(via)) => {
                        return Err(format!(
                            "`via` has {} places: a drag goes through {MOST_VIA} at most. Make two drags of it, or leave some out.",
                            via.len()
                        ));
                    }
                    Some(_) => return Err("`via` is a list of places the drag goes through, in order.".into()),
                };
                Does::Drag {
                    from: self.place(from)?,
                    via,
                    to: self.place(to)?,
                }
            }
            "type" => Does::Type {
                text: text("what's typed")?.to_string(),
                enter: match action.get("enter") {
                    None | Some(Value::Null) => true,
                    Some(enter) => enter.as_bool().ok_or("`enter` is true or false.")?,
                },
            },
            "key" => {
                let written = text("a key's name")?;
                let (key, with) = keys_written(written)?;
                held = Held {
                    shift: held.shift || with.shift,
                    alt: held.alt || with.alt,
                    cmd: held.cmd || with.cmd,
                };
                if held.cmd {
                    let said = keys_said(key, held);
                    let command = command_of(held.modifiers(), key).ok_or_else(|| {
                        format!(
                            "{said} is no command's keys here, and keys held with Cmd are only sent as a command's. \
                             gui_guide's `menus` topic lists each command with its keys; or choose the command from its menu (`menu`). \
                             Keys go to Broidy's window and never reach a dialog of the system's."
                        )
                    })?;
                    if command != Command::Import {
                        self.allowed(&command, &said, false)?;
                    }
                    let file = self.file(action, Some(&command))?;
                    self.allowed(&command, &said, file.is_some())?;
                    Does::Shortcut {
                        command,
                        keys: said,
                        file,
                    }
                } else {
                    Does::Key { key }
                }
            }
            "zoom" => Does::Zoom(self.zoom(given)?),
            _ => {
                let said = text("a color (\"#1f7a2e\"), or a thread's name or number")?.trim();
                if said.is_empty() {
                    return Err(
                        "`thread` says which thread: a color (\"#1f7a2e\", which takes the nearest the person's chart \
                         has), or a thread's name or its number in that chart."
                            .into(),
                    );
                }
                Does::Thread(said.to_string())
            }
        };
        if !matches!(does, Does::Menu { .. } | Does::Shortcut { .. } | Does::Click { .. }) {
            self.file(action, None)?;
        }
        Ok(Action { does, tip, held })
    }

    /// An object a step names, looked for in the design.
    fn there(&self, which: &Which) -> Result<(), String> {
        let objects = &self.design.objects;
        let found = match which {
            Which::Name(name) => objects.iter().any(|object| object.name == *name),
            Which::Index(index) => *index < objects.len(),
        };
        if found {
            return Ok(());
        }
        let asked = match which {
            Which::Name(name) => format!("no object called \"{name}\""),
            Which::Index(index) => format!("no object at {index}"),
        };
        let count = objects.len();
        let names: Vec<&str> = (objects.iter().rev().take(40).rev())
            .map(|object| object.name.as_str())
            .collect();
        let has = match count {
            0 => "it has no objects".to_string(),
            1 => format!("it has 1 object: {}", names.join(", ")),
            _ => format!("it has {count} objects: {}", names.join(", ")),
        };
        Err(format!(
            "The design has {asked} ({has}). None of the lesson has been shown. Give it again with the object as get_design \
             names it (a new object is named after its stitch and numbered on: \"Fill 2\"); or, if an earlier step makes \
             that object, give the lesson only as far as that step, with `more`, and the rest once it's there."
        ))
    }

    fn named(&self, place: &Place) -> Result<(), String> {
        match place {
            Place::Object { which, .. } => self.there(which),
            Place::Layer(name) => self.there(&Which::Name(name.clone())),
            Place::Control { .. } | Place::Mm(..) => Ok(()),
        }
    }
}

/// An object a step names, looked for in a design: there, or what's
/// said where it isn't (the names there are).
pub fn object_named(design: &Design, which: &Which) -> Result<(), String> {
    let spoken = words();
    let reader = Reader {
        design,
        spoken,
        menus: Vec::new(),
        english: Vec::new(),
        pictures: &[],
    };
    reader.there(which)
}

/// Whether an action may make objects or call them something else:
/// past it, a lesson's names are looked up when their step comes.
fn may_make(action: &Action) -> bool {
    match &action.does {
        Does::Tool(tool) => !matches!(tool, Tool::Select | Tool::Nodes | Tool::Hand | Tool::Measure),
        Does::Type { .. } => true,
        Does::Menu { command, .. } => command.as_ref().is_some_and(|command| !looks(command)),
        Does::Shortcut { command, .. } => !looks(command),
        Does::Key { key } => !matches!(
            key,
            Key::Escape | Key::Tab | Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight
        ),
        Does::Click { double, right, .. } => *double || *right || action.held.alt,
        Does::Drag { .. } => action.held.alt,
        Does::Panel(_) | Does::Point(_) | Does::Zoom(_) | Does::Thread(_) => false,
    }
}

/// A command that only changes how the cloth is looked at.
fn looks(command: &Command) -> bool {
    command.in_a_lesson()
        && !matches!(
            command,
            Command::Undo
                | Command::Redo
                | Command::Group
                | Command::Ungroup
                | Command::CreateOutlines
                | Command::RestoreLettering
        )
}

/// Reads what `teach` was called with: the steps, or what's wrong with
/// them, said by the step's number and the action's.
pub fn read(given: &Value, window: &Window<'_>) -> Result<Call, String> {
    let Some(lesson) = given.as_object() else {
        return Err("`teach` is called with an object: its `steps`.".into());
    };
    let video_title = match lesson.get("video_title") {
        None | Some(Value::Null) => None,
        Some(title) => Some(title.as_str().map(str::trim).ok_or(
            "`video_title` is what a video of the lesson opens on, in words: a string. (Left out, the video opens on \
             the lesson's `title`.)",
        )?),
    };
    let stop = match lesson.get("stop") {
        None | Some(Value::Null) => false,
        Some(stop) => stop.as_bool().ok_or("`stop` is true or false.")?,
    };
    if stop {
        if lesson.keys().any(|key| key != "stop" && !lesson[key].is_null()) {
            return Err("`stop` closes the open lesson, and is given by itself: nothing else with it.".into());
        }
        return Ok(Call::Stop);
    }
    let flag = |name: &str| match lesson.get(name) {
        None | Some(Value::Null) => Ok(false),
        Some(flag) => flag.as_bool().ok_or(format!("`{name}` is true or false.")),
    };
    if flag("show_draft")? {
        if lesson.keys().any(|key| key != "show_draft" && !lesson[key].is_null()) {
            return Err(
                "`show_draft` shows the lesson drafted last, as it was drafted, and is given by itself: nothing else \
                 with it. To change the lesson, draft it again."
                    .into(),
            );
        }
        return Ok(Call::ShowDraft);
    }
    let steps = match lesson.get("steps") {
        None | Some(Value::Null) => {
            return Err(
                "A lesson needs `steps`: a list of steps, each {\"say\": one short sentence, \"do\": [actions]}."
                    .into(),
            );
        }
        Some(Value::Array(steps)) => steps,
        Some(_) => {
            return Err("`steps` is a list of steps, each {\"say\": one short sentence, \"do\": [actions]}.".into());
        }
    };
    if steps.is_empty() {
        return Err("A lesson has at least one step: `steps` is empty.".into());
    }
    if steps.len() > MOST_STEPS_A_CALL && !(window.own && steps.len() <= MOST_STEPS) {
        return Err(format!(
            "This call has {} steps: one call takes {MOST_STEPS_A_CALL} at most. Give the first of them with `more`, \
             and teach the rest in another call.",
            steps.len()
        ));
    }
    let spoken = words();
    let reader = Reader {
        design: window.design,
        spoken,
        menus: menus_in(spoken),
        english: menus_in(Language::English.words()),
        pictures: window.pictures,
    };
    let mut read = Vec::new();
    for (place, step) in steps.iter().enumerate() {
        let number = place + 1;
        let say = step
            .get("say")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or_default();
        if say.is_empty() {
            return Err(format!(
                "Step {number} has no `say`: every step has the one short sentence that's shown while it's done."
            ));
        }
        // What it puts right of an earlier step, for a video of the
        // lesson: only looked over here, and kept with the step.
        if let Some(fixes) = step.get("fixes").filter(|fixes| !fixes.is_null()) {
            let wrong = |why: String| format!("Step {number}: `fixes` {why}");
            if !fixes.is_object() {
                return Err(wrong(
                    "is an object: `step`, the number of the earlier step it puts right, and `do`, what's done \
                     there in a video of the lesson."
                        .into(),
                ));
            }
            let earlier = fixes.get("step").and_then(Value::as_u64).filter(|step| *step >= 1);
            let Some(earlier) = earlier else {
                return Err(wrong(
                    "has no `step`: the number of the step it puts right, 1 or more.".into(),
                ));
            };
            // (Where the steps are a whole lesson's, the number is
            // one of theirs.)
            if !window.joining && lesson.get("from").is_none_or(Value::is_null) && earlier as usize >= number {
                return Err(wrong(format!(
                    "names step {earlier}, which isn't an earlier step than this one."
                )));
            }
            let instead = fixes
                .get("do")
                .and_then(Value::as_array)
                .filter(|actions| !actions.is_empty());
            let Some(instead) = instead else {
                return Err(wrong(
                    "has no `do`: the actions that step is shown with, one at least.".into(),
                ));
            };
            if instead.len() > MOST_ACTIONS {
                return Err(wrong(format!(
                    "has {} actions in its `do`: {MOST_ACTIONS} at most.",
                    instead.len()
                )));
            }
            for (at, action) in instead.iter().enumerate() {
                (reader.action(action)).map_err(|why| wrong(format!("has a `do` whose action {}: {why}", at + 1)))?;
            }
            if fixes.get("say").is_some_and(|say| !say.is_null() && !say.is_string()) {
                return Err(wrong("has a `say` that isn't words: a string, or left out.".into()));
            }
        }
        let actions = match step.get("do") {
            None | Some(Value::Null) => &Vec::new(),
            Some(Value::Array(actions)) => actions,
            Some(_) => return Err(format!("Step {number}: `do` is a list of actions.")),
        };
        if actions.len() > MOST_ACTIONS {
            return Err(format!(
                "Step {number} has {} actions: a step takes {MOST_ACTIONS} at most. Make two steps of it, \
                 parting where someone watching would stop to look.",
                actions.len()
            ));
        }
        let mut done = Vec::new();
        for (at, action) in actions.iter().enumerate() {
            let action = (reader.action(action)).map_err(|why| format!("Step {number}, action {}: {why}", at + 1))?;
            done.push(action);
        }
        // (The mark of a picture's part is the app's own to put: on a
        // step an agent wrote, it's nothing.)
        let mut given = step.clone();
        let part = match window.own {
            true => PartMark::read(step),
            false => {
                if let Some(given) = given.as_object_mut() {
                    given.remove("part");
                }
                None
            }
        };
        read.push(Step {
            say: say.to_string(),
            actions: done,
            given,
            part,
        });
    }
    let from = match lesson.get("from") {
        None | Some(Value::Null) => None,
        Some(from) => Some(from.as_u64().map_or(0, |from| from as usize)),
    };
    // What the design hasn't is said now, as far as the first action
    // that may make it. (Steps that take the place of an open lesson's
    // come after steps that may have made it.)
    if !window.joining && from.is_none() {
        'steps: for (place, step) in read.iter().enumerate() {
            for (at, action) in step.actions.iter().enumerate() {
                let places: Vec<&Place> = match &action.does {
                    Does::Click { at, .. } | Does::Point(at) => vec![at],
                    Does::Drag { from, to, .. } => vec![from, to],
                    _ => Vec::new(),
                };
                let found =
                    (places.into_iter().try_for_each(|place| reader.named(place))).and_then(|()| match &action.does {
                        Does::Zoom(ZoomTo::Object(which)) => reader.there(which),
                        _ => Ok(()),
                    });
                found.map_err(|why| format!("Step {}, action {}: {why}", place + 1, at + 1))?;
                if may_make(action) {
                    break 'steps;
                }
            }
        }
    }
    let title = lesson.get("title").and_then(Value::as_str).map(str::trim);
    let (more, draft, practice) = (flag("more")?, flag("draft")?, flag("practice")?);
    if practice && from.is_some() {
        return Err(
            "`practice` opens a lesson of its own on a copy beside the design, from its first step: `from`, which \
             changes the open lesson, is given without it."
                .into(),
        );
    }
    if draft && more {
        return Err(
            "A draft is the whole lesson, every step of it in the one call: leave `more` out. (A lesson too long \
             for one call is given without `draft`, in parts.)"
                .into(),
        );
    }
    if draft && from.is_some() {
        return Err(
            "`draft` tries a lesson of its own out of sight: `from`, which changes the open lesson, is given without it."
                .into(),
        );
    }
    Ok(Call::Steps(Given {
        title: title.filter(|title| !title.is_empty()).map(str::to_string),
        video_title: video_title.filter(|title| !title.is_empty()).map(str::to_string),
        steps: read,
        more,
        from,
        draft,
        practice,
    }))
}

#[cfg(test)]
mod tests;
