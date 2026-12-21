//! What an agent is told of the window (`gui_guide`), for writing a
//! lesson that plays: the tools, the menus and the panels by the names
//! the window has for them, in the language it speaks, and how a step
//! names a place. (What's on the screen at the moment, its `screen`
//! topic, is read from the window as it's drawn: see the app's
//! teaching.)

use crate::app::{MenuRow, menus_in};
use crate::panels::Panel;
use crate::tools::{PLACES, Tool};
use crate::words::words;
use eframe::egui::KeyboardShortcut;

/// A command's keys, as a step writes them: "Cmd+Shift+I".
pub fn keys_said(keys: &KeyboardShortcut) -> String {
    let mut said = String::new();
    let held = keys.modifiers;
    for (on, name) in [
        (held.command || held.ctrl || held.mac_cmd, "Cmd+"),
        (held.shift, "Shift+"),
        (held.alt, "Alt+"),
    ] {
        if on {
            said += name;
        }
    }
    said + keys.logical_key.name()
}

/// What a tool is for, in a line.
fn what_for(tool: Tool) -> &'static str {
    match tool {
        Tool::Select => {
            "picks objects (a click; a drag over bare cloth for several), moves them by a drag and resizes them by their frame's handles"
        }
        Tool::Nodes => "shows the points of the one object picked, to move them and reshape it",
        Tool::Hand => "drags the cloth about; changes nothing",
        Tool::Run => "draws a line by hand, sewn as a running stitch: one drag",
        Tool::Line => "a straight line of running stitch: a drag from one end to the other",
        Tool::Rectangle => "a rectangle, filled: a drag from corner to corner",
        Tool::Ellipse => "an ellipse, filled: a drag from corner to corner of its box",
        Tool::Polygon => "a polygon, filled: a drag from its middle to a corner",
        Tool::Star => "a star, filled: a drag from its middle to a point",
        Tool::Border => "draws an outline by hand, gone over through the same holes: one drag",
        Tool::Satin => "draws a line by hand, sewn as a satin column along it: one drag",
        Tool::SatinColumn => "a satin column between two sides: clicks place the points of one side, then the other",
        Tool::Fill => "draws a closed shape by hand, sewn as a fill: one drag round it",
        Tool::BlobBrush => "paints a fill with a round brush: a drag",
        Tool::Brush => "draws a stroke by hand in a brush's style: a drag",
        Tool::Pen => {
            "places a path's points one by one: a click is a corner, a drag a curve; Enter ends it, a click on the first point closes it"
        }
        Tool::Curvature => "places points the line curves through by itself: clicks; Enter ends it",
        Tool::Eraser => "rubs out what it's dragged over",
        Tool::Scissors => "cuts an outline where it's clicked",
        Tool::Shapes => "adds a ready-made shape: its button opens the shapes to choose from",
        Tool::Eye => "the Eye Generator: an eye drawn out by a drag, or made by a click",
        Tool::Flower => "the Flower Generator: a flower drawn out by a drag, or made by a click",
        Tool::Type => "sets words: a click on the cloth, then typing; the Lettering panel sets the font",
        Tool::TypeOnPath => "sets words along a line that's drawn: a click on the line",
        Tool::Measure => "says how far it is between two places: a drag; changes nothing",
        Tool::Eyedropper => "takes the thread of what's clicked",
        Tool::Repeat => "makes copies of what's picked: in a row, round a circle, or reflected",
        Tool::Rotate => "turns what's picked about a point: a click puts the point, a drag turns",
    }
}

fn what_sets(panel: Panel) -> &'static str {
    match panel {
        Panel::Layers => {
            "every object, layer and group as a row, the last sewn on top: a click on a row picks it; its eye hides it, its lock locks it"
        }
        Panel::Sequence => {
            "the order things are sewn in, by thread, and what the thread does after each (trim, jump, stop)"
        }
        Panel::Stitch => {
            "how what's picked is sewn: the kind of stitch and that kind's settings (spacing, length, angle, underlay…). Its rows are those of the object picked"
        }
        Panel::Lettering => "the words, font and size of the lettering picked, or of what the Type tool sets next",
        Panel::Transform => "where what's picked is and how large (X, Y, W, H), its turn, and flipping it",
        Panel::Path => "what's done to outlines: unite, cut one from another, break apart, simplify, round corners",
        Panel::Document => "the design's own: its name, hoop, cloth and machine",
        Panel::Assistant => "the agent's own panel: never part of a lesson",
    }
}

fn menus_told(rows: &[MenuRow], path: &mut Vec<String>, told: &mut String) {
    for row in rows {
        path.push(row.name.clone());
        if let Some(command) = &row.command {
            *told += &format!("- {}", path.join(" › "));
            if let Some(keys) = &row.keys {
                *told += &format!(" ({})", keys_said(keys));
            }
            if !command.in_a_lesson() {
                *told += " — not in a lesson";
                if *command == crate::app::Command::Import {
                    *told += ", but with \"file\": the whole path of the file to add";
                }
            }
            *told += "\n";
        }
        menus_told(&row.rows, path, told);
        path.pop();
    }
}

/// A topic of the guide, or, with none, how the window is laid out and
/// what the topics are.
pub fn topic(topic: Option<&str>, menus_in_window: bool) -> Result<String, String> {
    let said = words();
    match topic {
        None | Some("overview") => Ok(format!(
            "Broidy's window, for a lesson (teach). Names are as the window has them, in the language it speaks.\n\
             - Along the top: the menus{}, then a bar with the designs, save, undo and redo, export and sending.\n\
             - Down the left: the tools' bar. A button may have more tools behind it.\n\
             - In the middle: the cloth, with the hoop on it. Places on it are mm from the hoop's middle, x to the right, y down.\n\
             - At the sides, or floating: the panels ({}). A closed or folded one is opened by the teacher on the way.\n\
             - Under the cloth: a bar with how the tool in hand is set, or what's done to what's picked.\n\
             - Along the foot: the zoom, the unit and what the cloth shows.\n\n\
             Topics: tools (every tool, its key, what it's for), menus (every command, its keys, whether a lesson may choose it), \
             panels (what each sets), places (how a step names a control, an object, a spot), by_hand (how the usual things are done), \
             screen (what's on the screen now, by the names a step uses, and how the open lesson stands).",
            if menus_in_window { "" } else { " (the system's own on this computer: a lesson's menu steps draw them in the window while it's open)" },
            (Panel::ALL.iter())
                .filter(|panel| **panel != Panel::Assistant)
                .map(|panel| panel.title())
                .collect::<Vec<_>>()
                .join(", ")
        )),
        Some("tools") => {
            let mut told = "The tools, down the tools' bar; {\"tool\": name} takes one. A tool behind another's button is \
                            offered when that button is held, or pressed with the other button: the teacher does that by itself.\n"
                .to_string();
            for place in PLACES {
                for (at, tool) in place.iter().enumerate() {
                    let behind = match at {
                        0 => String::new(),
                        _ => format!(", behind {}", place[0].name()),
                    };
                    told += &format!(
                        "- {} (key {}{behind}): {}.\n",
                        tool.name(),
                        tool.key().name(),
                        what_for(*tool)
                    );
                }
            }
            told += &format!(
                "The generators ({}, {}) are behind {}, as {}: the teacher takes them as their keys do.\n\
                 After the tools: the thread drawn with (\"{}\"), a button that opens the threads to choose from.",
                Tool::Eye.name(),
                Tool::Flower.name(),
                Tool::Shapes.name(),
                said.eye.smart_objects,
                said.thread_color
            );
            Ok(told)
        }
        Some("menus") => {
            let mut told = "The menus; {\"menu\": path} chooses a command, {\"key\": its keys} runs one (Cmd is Ctrl on Windows and Linux). \
                            A lesson stays within the design: what's marked isn't a lesson's to choose (point at it, or tell the person).\n"
                .to_string();
            menus_told(&menus_in(said), &mut Vec::new(), &mut told);
            told += &format!(
                "- {} (Cmd+Z) and {} (Cmd+Shift+Z): by their keys, or their buttons in the top bar.\n",
                said.undo, said.redo
            );
            told += "There's no command that lets go of what's picked: press Escape, or click bare cloth with the Select tool.";
            Ok(told)
        }
        Some("panels") => {
            let mut told = "The panels; {\"panel\": name} brings one into view, and a control in one is named with its panel: \
                            {\"label\": name, \"panel\": name}.\n"
                .to_string();
            for panel in Panel::ALL {
                told += &format!("- {}: {}.\n", panel.title(), what_sets(panel));
            }
            told += "A panel's rows are those of what's picked: with nothing picked, most are empty. The `screen` topic lists \
                     each panel's controls as they are now.";
            Ok(told)
        }
        Some("places") => Ok("How a step names a place:\n\
             - a control, by the name the window has for it: \"Undo\"; or {\"label\": name, \"panel\": a panel, \"kind\": a kind} \
             where the name alone could be several things. Kinds: button, field, slider, checkbox, menu item, tab, row, text. \
             A name is matched whatever its case, with or without the colon or the dots it ends in, and by its start where \
             it goes on in brackets (\"Red\" for \"Red (800)\").\n\
             - a number's box, by its row's name with kind \"field\": click it, then {\"type\": the number}.\n\
             - a slider, by its name with kind \"slider\": dragged from the slider to the same slider with \"at\": \
             [across, 0.5], how far along it from 0 to 1 (a control's `at` is over the control itself; its middle \
             where it isn't said). The setting is the nearest the slider takes there: where a number matters, \
             look at `screen` after, or type it where the row has a field.\n\
             - an object on the cloth: {\"object\": its name as get_design gives it, or its place in the design from 0}; \
             with \"at\": [across, down], each 0 to 1 over its bounds, for a point of it. With no `at` the teacher finds a \
             spot where a click takes that object and no other, and goes to its row in the Layers panel where there's none.\n\
             - a spot of the cloth: {\"mm\": [x, y]}, from the hoop's middle, x to the right, y down. The teacher brings it \
             into view first.\n\
             - an object's row in the Layers panel: {\"layer\": its name}.\n\
             The teacher's pointer lands exactly where a step says. A spot under the lesson's bar is reached by sliding the cloth."
            .to_string()),
        Some("by_hand") => Ok(format!(
            "How the usual things are done by hand, as a lesson's steps:\n\
             - Draw a shape: {{\"tool\": \"{rectangle}\"}}, then {{\"drag\": {{\"from\": {{\"mm\": [-20, -15]}}, \"to\": {{\"mm\": [20, 15]}}}}}}. \
             A polygon and a star are dragged from their middle. What's drawn stays picked.\n\
             - Draw a line by hand ({run}, {satin}, {fill}, {brush}): one drag with the places it goes through in `via`.\n\
             - Draw a path point by point ({pen}): a click for each corner, {{\"key\": \"Enter\"}} to end it.\n\
             - Pick an object: {{\"tool\": \"{select}\"}}, then {{\"click\": {{\"object\": name}}}}. Let go of what's picked: {{\"key\": \"Escape\"}}.\n\
             - Move it: a drag from {{\"object\": name}} to a spot. Resize it: click the {transform} panel's W or H field and type.\n\
             - Change how it's sewn: pick it, then the {stitch} panel's controls (see the `screen` topic for the rows it has for that object).\n\
             - Change its thread: pick it, click \"{thread}\" in the tools' bar, then click the thread in the list.\n\
             - Take a change back: {{\"key\": \"Cmd+Z\"}}.\n\
             - Look closer: {{\"zoom\": {{\"object\": name}}}}; and {{\"menu\": \"{view} › {fit}\"}} after.\n\
             - Explain without changing: {{\"point\": place, \"tip\": the words}}.",
            rectangle = Tool::Rectangle.name(),
            run = Tool::Run.name(),
            satin = Tool::Satin.name(),
            fill = Tool::Fill.name(),
            brush = Tool::Brush.name(),
            pen = Tool::Pen.name(),
            select = Tool::Select.name(),
            transform = Panel::Transform.title(),
            stitch = Panel::Stitch.title(),
            thread = said.thread_color,
            view = menus_in(said).get(2).map_or("View", |menu| menu.name.as_str()),
            fit = said.zoom_to_fit,
        )),
        Some(other) => Err(format!(
            "The guide has no topic \"{other}\". Its topics: tools, menus, panels, places, by_hand, screen."
        )),
    }
}
