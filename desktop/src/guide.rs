//! What an agent is told of the window (`gui_guide`), for writing a
//! lesson that plays: the tools, the menus and the panels by the names
//! the window has for them, in the language it speaks, and how a step
//! names a place. It's given whole, in one answer, and the Agent
//! panel's own teacher has it in what it's told first, so that a lesson
//! is written without a call for any of it; every command of the menus
//! is a topic of its own, asked for where it's needed. (What's on the
//! screen at the moment, its `screen` topic, is read from the window as
//! it's drawn: see the app's teaching.)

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
        Tool::Border => {
            "sews a border round the object it's clicked on, along that object's own edge: a click on the object"
        }
        Tool::Satin => "draws a line by hand, sewn as a satin column along it: one drag",
        Tool::SatinColumn => "a satin column between two sides: clicks place the points of one side, then the other",
        Tool::Fill => "draws a closed shape by hand, sewn as a fill: one drag round it",
        Tool::BlobBrush => "paints a fill with a round brush: a drag",
        Tool::Brush => "draws a stroke by hand in a brush's style: a drag",
        Tool::Pen => {
            "places a path's points one by one: a click is a corner, a drag a curve; Enter ends it, a click on the first point closes it"
        }
        Tool::Curvature => {
            "places points the line curves through by itself: clicks; a second click on a point makes it a corner, a click on the first point closes it, Enter ends it open"
        }
        Tool::Eraser => "rubs out what it's dragged over",
        Tool::Scissors => "cuts an outline where it's clicked",
        Tool::Shapes => "adds a ready-made shape: its button opens the shapes to choose from",
        Tool::Eye => {
            "the Eye Generator: an eye drawn out by a drag from corner to corner of its box; a click makes a small one"
        }
        Tool::Flower => {
            "the Flower Generator: a flower drawn out by a drag from corner to corner of its box; a click makes a small one. Its threads are its own, not the one chosen"
        }
        Tool::Type => {
            "sets words: a click on the cloth, then typing, the words centred on the click; the Lettering panel sets the font"
        }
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
        Panel::Transform => {
            "where what's picked is and how large (fields: X and Y, its middle's, in mm from the hoop's middle as a spot's `mm` is; its width and height), its turn, and flipping it"
        }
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

/// How the window is laid out.
fn layout(menus_in_window: bool) -> String {
    format!(
        "Broidy's window, for a lesson (teach). Names are as the window has them, in the language it speaks.\n\
         - Along the top: the menus{}, then a bar with the designs, save, undo and redo, export and sending.\n\
         - Down the left: the tools' bar. A button may have more tools behind it.\n\
         - In the middle: the cloth, with the hoop on it. Places on it are mm from the hoop's middle, x to the right, y down.\n\
         - At the sides, or floating: the panels ({}). A closed or folded one is opened by the teacher on the way.\n\
         - Under the cloth: a bar with how the tool in hand is set, or what's done to what's picked.\n\
         - Along the foot: the zoom, the unit and what the cloth shows.",
        if menus_in_window {
            ""
        } else {
            " (the system's own on this computer: a lesson's menu steps draw them in the window while it's open)"
        },
        (Panel::ALL.iter())
            .filter(|panel| **panel != Panel::Assistant)
            .map(|panel| panel.title())
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// Every tool, its key, the button it's behind and what it's for.
fn tools() -> String {
    let said = words();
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
    let comes = crate::tools::ToolSettings::default();
    told += &format!(
        "The generators ({}, {}) are behind {}, as {}: the teacher takes them as their keys do.\n\
         After the tools: the thread drawn with (\"{}\"), a button that opens the threads to choose from: \
         {{\"thread\": a color}} chooses one there.\n\
         With {} or {} in hand, the bar under the cloth has how the next one is drawn, on sliders: \"{}\" ({} to \
         {}; a polygon comes with {}); \"{}\" ({} to {}; a star comes with {}) and \"{}\". They're there only \
         while that tool is in hand, and change nothing that's drawn already. Leave them where the usual is wanted.",
        Tool::Eye.name(),
        Tool::Flower.name(),
        Tool::Shapes.name(),
        said.eye.smart_objects,
        said.thread_color,
        Tool::Polygon.name(),
        Tool::Star.name(),
        said.sides,
        crate::tools::POLYGON_SIDES.0,
        crate::tools::POLYGON_SIDES.1,
        comes.polygon_sides,
        said.star_points,
        crate::tools::STAR_POINTS.0,
        crate::tools::STAR_POINTS.1,
        comes.star_points,
        said.star_inner
    );
    told
}

/// Every command, its keys, and whether a lesson may choose it.
fn menus() -> String {
    let said = words();
    let mut told = "The menus; {\"menu\": path} chooses a command, {\"key\": its keys} runs one (Cmd is Ctrl on Windows and Linux). \
                    A lesson stays within the design: what's marked isn't a lesson's to choose (point at it, or tell the person).\n"
        .to_string();
    menus_told(&menus_in(said), &mut Vec::new(), &mut told);
    told += &format!(
        "- {} (Cmd+Z) and {} (Cmd+Shift+Z): by their keys, or their buttons in the top bar.\n",
        said.undo, said.redo
    );
    told += "There's no command that lets go of what's picked: press Escape, or click bare cloth with the Select tool.";
    told
}

/// The panels, and what each sets.
fn panels() -> String {
    let mut told = "The panels; {\"panel\": name} brings one into view, and a control in one is named with its panel: \
                    {\"label\": name, \"panel\": name}.\n"
        .to_string();
    for panel in Panel::ALL {
        told += &format!("- {}: {}.\n", panel.title(), what_sets(panel));
    }
    told += "A panel's rows are those of what's picked: with nothing picked, most are empty. The `screen` topic lists \
             each panel's controls as they are now.";
    told
}

/// How a step names a control, an object or a spot.
fn places() -> String {
    "How a step names a place:\n\
     - a control, by the name the window has for it: \"Undo\"; or {\"label\": name, \"panel\": a panel, \"kind\": a kind} \
     where the name alone could be several things. Kinds: button, field, slider, checkbox, menu item, tab, row, text. \
     A name is matched whatever its case, with or without the colon or the dots it ends in, and by its start where \
     it goes on in brackets (\"Red\" for \"Red (800)\").\n\
     - a number's box, by its row's name with kind \"field\": click it, then {\"type\": the number}.\n\
     - a slider, by its name with kind \"slider\": dragged from the slider to the same slider with \"at\": \
     [across, 0.5], how far along it from 0 to 1 (a control's `at` is over the control itself; its middle \
     where it isn't said): `across` is the share of the slider's range, (the number − its least) / (its most − \
     its least), and the setting the nearest the slider takes there; where the range isn't known, look at \
     `screen` after, or type the number where the row has a field. A click on a slider sets it to where it's \
     clicked: `point` at one to show it.\n\
     - an object on the cloth: {\"object\": its name as get_design gives it, or its place in the design from 0}; \
     with \"at\": [across, down], each 0 to 1 over its bounds, for a point of it. With no `at` the teacher finds a \
     spot where a click takes that object and no other, and goes to its row in the Layers panel where there's none.\n\
     - a spot of the cloth: {\"mm\": [x, y]}, from the hoop's middle, x to the right, y down. The teacher brings it \
     into view first.\n\
     - an object's row in the Layers panel: {\"layer\": its name}.\n\
     The teacher's pointer lands exactly where a step says. A spot under the lesson's bar is reached by sliding the cloth."
        .to_string()
}

/// How the usual things are done by hand, as a lesson's steps.
fn by_hand() -> String {
    let said = words();
    format!(
        "How the usual things are done by hand, as a lesson's steps:\n\
         - Draw an exact shape with its own tool: {{\"tool\": \"{rectangle}\"}}, then \
         {{\"drag\": {{\"from\": {{\"mm\": [-20, -15]}}, \"to\": {{\"mm\": [20, 15]}}}}}}: {rectangle} and {ellipse} from corner \
         to corner, {polygon} and {star} from their middle. A closed shape begins as a fill, a line as a running stitch, \
         and is named after its stitch, numbered on (\"Fill 2\"). What's just been drawn isn't picked.\n\
         - Any other outline is drawn point by point. Where any of it curves, {curvature}: a click for each point \
         round it, in order; a second click on a point just placed makes it a corner (the first point too, clicked \
         twice before the next: the click that closes the outline doesn't make it one); a click on the first point \
         closes it, {{\"key\": \"Enter\"}} leaves it open. Few points, evenly placed: one about every 30° to 45° the \
         line turns (two or three between the ends of a quarter circle, five for a half circle), and never one alone \
         between two corners, which draws it flat; two corners with no point between them are joined by a straight \
         side, so a slice of a circle or a dome is one outline, a corner at each end of its straight sides. {pen} \
         only where every side is straight: \
         a click for each corner, a click on the first point to close it, {{\"key\": \"Enter\"}} to end it open. A \
         round edge is never made of the {pen}'s straight pieces. Draw in close first (`zoom`) where points lie a \
         few mm apart.\n\
         - Parts lie side by side, the edge two of them share given the same points in both: not a fill \
         laid over a fill, which sews twice as dense there, unless the lesson is about layering. No shape is laid \
         under parts that cover it: what shows of it between them is drawn as parts of its own. Only a small detail (an eye, a window) lies on a larger part.\n\
         - An outline round a shape is made from the shape: {{\"tool\": \"{border}\"}}, then \
         {{\"click\": {{\"object\": name}}}} sews a border along that object's own edge, a new object in a darker tone \
         of its thread, left picked ({{\"thread\": …}} after it gives it another). Never trace a shape's edge by hand.\n\
         - The tools that draw by one drag of the hand ({run}, {satin}, {fill}, {brush}, {blob}: the places it goes \
         through in `via`) are only for a lesson about drawing freehand, or where the person asks for that tool: \
         never for a shape that has an exact outline.\n\
         - Draw over a picture: reference_shapes reads it and plans every click, and teach shows the plan \
         (`reference_drawing`). In steps of your own, a picture it has read is laid with \
         {{\"click\": {{\"label\": \"{add}\", \"panel\": \"{layers}\"}}}}, then {{\"click\": \"{reference}\", \"file\": its whole path}}.\n\
         - Choose a thread: {{\"thread\": \"#1f7a2e\"}} takes the thread nearest that color in the chart the person uses; \
         {{\"thread\": \"Red\"}} or {{\"thread\": \"1624\"}} takes one by its name or its number there. The teacher's hand \
         opens \"{thread}\" under the tools, finds the thread (a maker's chart is searched, a list scrolled) and clicks it: \
         one action, and no thread is looked up for it. It's the thread of what's drawn next, so it comes before the \
         shape's tool and drag, in the same step. Whatever is picked is sewn in it too: to change an object's thread, \
         pick the object first; to leave what's picked alone, {{\"key\": \"Escape\"}} first.\n\
         - Pick an object: {{\"tool\": \"{select}\"}}, then {{\"click\": {{\"object\": name}}}}, or its row in the {layers} \
         panel ({{\"click\": {{\"layer\": name}}}}) where it lies under others. A click on an object in a group takes the \
         group. Let go of what's picked: {{\"key\": \"Escape\"}}.\n\
         - Move it: a drag from {{\"object\": name}} to a spot. Resize it: click the {transform} panel's {width} or \
         {height} field ({{\"label\": \"{width}\", \"panel\": \"{transform}\", \"kind\": \"field\"}}) and {{\"type\": \"40\"}}.\n\
         - Change how it's sewn: pick it, one object alone, then the {stitch} panel's controls. Its rows are those of \
         the object picked: read the `screen` topic once it's picked where a row's exact name is needed.\n\
         - Lettering: the {type_tool} tool, a click on the cloth where the middle of the words is to be, then \
         typing; the {lettering} panel sets it.\n\
         - Take a change back: {{\"key\": \"Cmd+Z\"}}.\n\
         - Look closer: {{\"zoom\": {{\"object\": name}}}}; and {{\"menu\": \"{view} › {fit}\"}} after.\n\
         - Explain without changing: {{\"point\": place, \"tip\": the words}}.\n\
         - What's under an open window or list can't be pressed: close it first (its own button, or {{\"key\": \"Escape\"}}).",
        rectangle = Tool::Rectangle.name(),
        ellipse = Tool::Ellipse.name(),
        polygon = Tool::Polygon.name(),
        star = Tool::Star.name(),
        run = Tool::Run.name(),
        satin = Tool::Satin.name(),
        fill = Tool::Fill.name(),
        brush = Tool::Brush.name(),
        blob = Tool::BlobBrush.name(),
        border = Tool::Border.name(),
        pen = Tool::Pen.name(),
        curvature = Tool::Curvature.name(),
        add = said.add,
        reference = said.reference_image,
        select = Tool::Select.name(),
        type_tool = Tool::Type.name(),
        layers = Panel::Layers.title(),
        transform = Panel::Transform.title(),
        stitch = Panel::Stitch.title(),
        lettering = Panel::Lettering.title(),
        thread = said.thread_color,
        width = said.width,
        height = said.height,
        view = menus_in(said).get(2).map_or("View", |menu| menu.name.as_str()),
        fit = said.zoom_to_fit,
    )
}

/// The guide whole, in one answer: the window's layout, every tool,
/// the panels, how a step names a place and how the usual things are
/// done by hand. What it leaves out is asked for by topic, where it's
/// needed at all: every command of the menus, and what's on the screen
/// at the moment.
pub fn whole(menus_in_window: bool) -> String {
    [
        layout(menus_in_window),
        tools(),
        panels(),
        places(),
        by_hand(),
        "That's the whole of the guide: a lesson is written from it without reading more. Two topics are left to \
         ask for, where a step needs them: `menus`, every command with its keys and whether a lesson may choose \
         it; and `screen`, what's on the screen now by the names a step uses (each panel's rows as they are for \
         what's picked, the bar under the cloth with where each slider stands, what's open), and how the open \
         lesson stands."
            .to_string(),
    ]
    .join("\n\n")
}

/// What the Agent panel's own teacher is told first: who it is and how
/// it teaches (the server's own words), and then the window, whole, by
/// the names it has in the language the app speaks: nothing of it is
/// left to call for before a first lesson.
pub fn teachers_brief(menus_in_window: bool) -> String {
    format!(
        "{}\n\nBroidy's window\n{}",
        broidy_mcp::ask::TEACHER,
        whole(menus_in_window)
    )
}

/// The guide: whole, with no topic; or one of its topics. (Those that
/// are parts of the whole are still answered by name.)
pub fn topic(topic: Option<&str>, menus_in_window: bool) -> Result<String, String> {
    match topic {
        None | Some("overview") => Ok(whole(menus_in_window)),
        Some("tools") => Ok(tools()),
        Some("menus") => Ok(menus()),
        Some("panels") => Ok(panels()),
        Some("places") => Ok(places()),
        Some("by_hand") => Ok(by_hand()),
        Some(other) => Err(format!(
            "The guide has no topic \"{other}\". With no topic it's given whole; its topics are menus and screen."
        )),
    }
}
