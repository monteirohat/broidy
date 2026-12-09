//! The tools an agent is offered: what each is called, what it's for,
//! and what it's called with.

use crate::args::Args;
use crate::session::{Said, Session};
use serde_json::{Value, json};

/// How a thread is asked for, wherever one is.
const THREAD: &str = "The thread: a color (\"#c8102e\"), or a spool of a maker's chart, by its number \
({\"chart\": \"madeira\", \"number\": \"1838\"}) or as the nearest to a color ({\"chart\": \"madeira\", \"near\": \"#c8102e\"}). \
Charts: brother, janome, isacord, sulky, robison_anton, madeira.";

/// How a stitch is asked for: said once, where shapes are added.
const STITCH: &str = "How it's sewn: {\"kind\": …} and that kind's settings. A setting left out follows the cloth. Lengths in mm, angles in degrees clockwise from level.
Along the outline:
- run: a line of stitches. length; passes (times the line is sewn, 1); bean (times each stitch is sewn, 1; 3 is a triple stitch).
- satin: a column of stitches from side to side. column: \"centerline\" (the path is its middle, `width` mm wide, 3 where it isn't said), \"rails\" (the path's two lines are its sides) or \"auto\" (a closed shape, sewn as a column along its length: lettering, strokes). spacing; style: satin, zigzag, s_stitch; pull; lean.
- blanket: a line with a prong off it at each step. spacing; width; flip.
- border: the outline gone over through the same holes. length; passes (2).
- manual: the needle goes down at each point of the path.
Over what a closed outline encloses:
- fill: rows of stitches. angle; spacing (between rows); length; pattern: plain, brick, chevron, wave, diamond, scatter; fade (-100 to 100); turning (true: the rows turn with a bending shape).
- contour: rings following the outline inward. spacing; length; spiral.
- ripple: open lines following the outline inward. spacing; length; spiral.
- meander: one wandering line, as quilting. spacing; length.
- cross: a grid of crosses. cell.
- motif: a small figure in rows. motif: wave, chevron, scallop, loop, steps; size; spacing; angle; layout: grid, brick, brick_column, hex, hex_column.
- sashiko: a Japanese pattern in running stitch. pattern: asanoha, uroko, kikko, igeta, sayagata, seigaiha, amime, shippo, yabane, tatewaku; size; angle; bean.
- tartan: woven stripes. sett: [{\"color\": \"#rrggbb\", \"width\": 4}, …]; angle; spacing.
- applique: cloth sewn on: a placement line, a tack-down and a satin cover, the machine stopping between. width; spacing.";

struct Tool {
    name: &'static str,
    title: &'static str,
    description: String,
    /// What it's called with: each argument's schema, and which are needed.
    arguments: Value,
    needed: &'static [&'static str],
    /// It's about a design: called with the design's file.
    design: bool,
    /// It only looks: nothing is changed, nothing written.
    looks: bool,
    /// It can take away what was there.
    removes: bool,
    run: fn(&mut Session, &Args) -> Said,
}

fn ids(what: &str) -> Value {
    json!({"type": "array", "items": {"type": "integer"}, "description": what})
}

/// A group, or a layer, named in place of its objects.
fn group() -> Value {
    json!({"type": "integer", "description": "A group's id: every object in it, and in the groups inside it."})
}

fn layer() -> Value {
    json!({"type": "integer", "description": "A layer's id: every object in it."})
}

fn pair(what: &str) -> Value {
    json!({"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2, "description": what})
}

/// The tools there are with designs kept as files.
fn of_files() -> Vec<Tool> {
    let hoop = json!({
        "type": "object",
        "properties": {"width": {"type": "number"}, "height": {"type": "number"}},
        "required": ["width", "height"],
        "description": "The hoop: the room there is to sew, mm. 100 × 100 where it isn't said.",
    });
    let fabric = json!({
        "type": "string",
        "enum": ["woven", "light_woven", "knit", "stretch_knit", "cap", "soft_cap", "pile", "leather"],
        "description": "The cloth it's sewn on: what stitches are spaced and lengthened by where an object doesn't say.",
    });
    let replace = json!({"type": "boolean", "description": "Write over a file that's there already."});
    let thread = json!({"description": THREAD});
    let stitch = |what: &str| json!({"type": "object", "description": what});
    vec![
        Tool {
            name: "new_design",
            title: "New design",
            description: "Starts an empty design, kept as an SVG file. That file is the design: every other tool is called with its path, and writes each change to it at once.".into(),
            arguments: json!({
                "design": {"type": "string", "description": "Where to keep it: a path ending in .svg."},
                "name": {"type": "string", "description": "What it's called. The file's name where it isn't said."},
                "hoop": hoop,
                "fabric": fabric,
                "replace": replace,
            }),
            needed: &["design"],
            design: false,
            looks: false,
            removes: true,
            run: Session::new_design,
        },
        Tool {
            name: "import_design",
            title: "Make a design of a drawing or a machine's file",
            description: "Makes a design of a file that isn't one: an SVG drawing becomes a design made of its shapes (a wide stroke a satin, a thin one a running stitch, a filled shape a fill); a machine's file (dst, exp, pes, pec, jef, vp3, pen) becomes its stitches, to move, recolor and reorder. The file it's made from is left as it is.".into(),
            arguments: json!({
                "from": {"type": "string", "description": "The drawing or machine's file to make it of."},
                "design": {"type": "string", "description": "Where to keep the design: a path ending in .svg."},
                "replace": replace,
            }),
            needed: &["from", "design"],
            design: false,
            looks: false,
            removes: true,
            run: Session::import_design,
        },
        Tool {
            name: "get_design",
            title: "Describe design",
            description: "A design in brief: its hoop and cloth, its threads, and each object in sewing order (the last is on top) with its id, kind of stitch, thread, bounds [left, top, right, bottom] and number of stitches.".into(),
            arguments: json!({}),
            needed: &[],
            design: true,
            looks: true,
            removes: false,
            run: Session::get_design,
        },
        Tool {
            name: "set_design",
            title: "Change design settings",
            description: "Changes what holds for the whole design: its name, hoop, cloth and settings. Only what's given changes.".into(),
            arguments: json!({
                "name": {"type": "string"},
                "author": {"type": "string"},
                "notes": {"type": "string"},
                "hoop": hoop,
                "fabric": fabric,
                "cloth_color": {"type": ["string", "null"], "description": "The color of the cloth it's shown on, \"#rrggbb\"; null for the usual."},
                "settings": {
                    "type": "object",
                    "description": "min_stitch (mm: shorter stitches are merged); lock: {style: none|back|triangle, length, stitches} (the ties where the thread starts and is cut); remove_overlaps (don't fill what a later fill covers); overlap (mm a fill still reaches under the one that covers it); connect (mm: a gap up to this long is sewn across, not cut); blend; narrow_satin.",
                },
            }),
            needed: &[],
            design: true,
            looks: false,
            removes: false,
            run: Session::set_design,
        },
        Tool {
            name: "add_shape",
            title: "Add a shape",
            description: "Draws a shape and says how it's sewn. It's sewn last, on top of what's there. Places are mm from the middle of the hoop, x to the right, y down.".into(),
            arguments: json!({
                "shape": {
                    "type": "object",
                    "description": "What to draw, by `kind`: \
{\"kind\": \"rect\", \"center\": [x, y], \"width\", \"height\"}; \
{\"kind\": \"ellipse\", \"center\", \"width\", \"height\"}; \
{\"kind\": \"circle\", \"center\", \"radius\"}; \
{\"kind\": \"polygon\", \"points\": [[x, y], …], \"closed\": true}; \
{\"kind\": \"regular_polygon\", \"center\", \"radius\", \"sides\"}; \
{\"kind\": \"star\", \"center\", \"outer\", \"inner\", \"points\"}; \
{\"kind\": \"line\", \"from\": [x, y], \"to\": [x, y]}; \
{\"kind\": \"path\", \"d\": SVG path data, in mm}; \
{\"kind\": \"ready\", \"id\": one of list_shapes, \"center\", \"size\": its longer side}. \
`center` is [0, 0] where it isn't said.",
                },
                "stitch": stitch(STITCH),
                "thread": thread,
                "name": {"type": "string", "description": "What to call it."},
            }),
            needed: &["shape", "stitch", "thread"],
            design: true,
            looks: false,
            removes: false,
            run: Session::add_shape,
        },
        Tool {
            name: "add_text",
            title: "Add lettering",
            description: "Sets words in a font. In a single-line font they're sewn along their strokes in a running stitch (good from about 4 mm); in any other, as a fill, or as satin with `stitch`: {\"kind\": \"satin\", \"column\": \"auto\"} (the usual for letters 6 to 25 mm tall).".into(),
            arguments: json!({
                "text": {"type": "string", "description": "The words. A line break starts a new line."},
                "size": {"type": "number", "description": "The font's size, mm: about the height of a line."},
                "font": {"type": "string", "description": "The font's family, one of list_fonts. Oswald where it isn't said."},
                "at": pair("Where the first line stands: its middle (or its start or end, as it's aligned), on the line the letters stand on. [0, 0] where it isn't said."),
                "angle": {"type": "number", "description": "How far it's turned, degrees clockwise."},
                "align": {"type": "string", "enum": ["start", "middle", "end"], "description": "Which part of each line is at `at`. middle where it isn't said."},
                "bold": {"type": "boolean"},
                "italic": {"type": "boolean"},
                "letter_spacing": {"type": "number", "description": "More room between letters, mm; less, when negative."},
                "line_spacing": {"type": "number", "description": "From one line to the next, in sizes."},
                "baseline": {
                    "type": "object",
                    "description": "What the lines stand on, where it isn't a level line: {\"kind\": \"arc\", \"radius\": 40} (round a circle: over the top of one below when positive, round the bottom of one above when negative), or {\"kind\": \"along\", \"line\": SVG path data, \"start\": 0 to 1, \"flip\": false} (along a drawn line).",
                },
                "stitch": stitch("How it's sewn, where it isn't the font's usual: as in add_shape."),
                "thread": thread,
                "name": {"type": "string", "description": "What to call it. Its words where it isn't said."},
            }),
            needed: &["text", "size", "thread"],
            design: true,
            looks: false,
            removes: false,
            run: Session::add_text,
        },
        Tool {
            name: "add_photo",
            title: "Add a photo",
            description: "Brings a picture in (PNG, JPEG, BMP or GIF) to be sewn from its light and dark, in one thread: a dark thread on light cloth, or with dark_cloth a light one on dark. The picture is kept in the design's file.".into(),
            arguments: json!({
                "picture": {"type": "string", "description": "The picture's file."},
                "width": {"type": "number", "description": "How wide it's sewn, mm. Its height follows the picture's."},
                "center": pair("Where its middle is. [0, 0] where it isn't said."),
                "stitch": stitch("How it's sewn, where it isn't the usual. style: \"flash\" (rows across the picture, wide where it's dark: angle; spacing between rows, 1.6; density, 0.45; run, 2.5; min_width; thread_width; gamma) or \"reef\" (one line of running stitch wandering over it, close where it's dark: spacing, 0.8; open, 10; stitch, 2; detail, 0 to 2; winding, 0 in short twigs to 0.9 in long passages; seed). For either: contrast (-100 to 100); dark_cloth (true: sewn in a light thread on dark cloth); background (0 to 1: the photo's plain background is left bare, more with a higher number; null sews it). update_object changes these later, the same way."),
                "thread": thread,
                "name": {"type": "string", "description": "What to call it. The picture's name where it isn't said."},
            }),
            needed: &["picture", "width"],
            design: true,
            looks: false,
            removes: false,
            run: Session::add_photo,
        },
        Tool {
            name: "list_fonts",
            title: "List fonts",
            description: "The fonts there are to set words in: Broidy's own, which of those are single-line, and, when asked, the computer's.".into(),
            arguments: json!({"computer": {"type": "boolean", "description": "The computer's fonts too."}}),
            needed: &[],
            design: false,
            looks: true,
            removes: false,
            run: Session::list_fonts,
        },
        Tool {
            name: "get_object",
            title: "Describe an object",
            description: "Everything about one object: its outline (SVG path data, mm), its stitch and every setting, its thread, its lettering, how many stitches it has.".into(),
            arguments: json!({
                "id": {"type": "integer"},
                "outline": {"type": "boolean", "description": "Its outline in full, however long it is (lettering's and a machine file's are long)."},
            }),
            needed: &["id"],
            design: true,
            looks: true,
            removes: false,
            run: Session::get_object,
        },
        Tool {
            name: "update_object",
            title: "Change an object",
            description: "Changes one object. Only what's given changes.".into(),
            arguments: json!({
                "id": {"type": "integer"},
                "name": {"type": "string"},
                "thread": thread,
                "stitch": stitch("As in add_shape. With the same kind (or none said), only the settings given change, and one given as null goes back to the cloth's; with another kind, it's sewn in that kind from the start."),
                "path": {"type": "string", "description": "A new outline: SVG path data, mm."},
                "text": {
                    "type": "object",
                    "description": "What of its lettering to change: text, font, size, align, bold, italic, letter_spacing, line_spacing, baseline (as in add_text).",
                },
                "hidden": {"type": "boolean", "description": "Not shown and not sewn."},
                "locked": {"type": "boolean"},
                "trim_before": {"type": "boolean", "description": "Cut the thread before it."},
                "trim_after": {"type": "boolean", "description": "Cut the thread after it."},
                "stop_after": {"type": "boolean", "description": "Pause the machine after it."},
                "keep": {"type": "boolean", "description": "Sewn whole even where a later fill covers it."},
            }),
            needed: &["id"],
            design: true,
            looks: false,
            removes: false,
            run: Session::update_object,
        },
        Tool {
            name: "transform_objects",
            title: "Move, turn or resize objects",
            description: "Resizes, then turns, then moves the objects, together. Stitches aren't stretched: they're worked out again.".into(),
            arguments: json!({
                "ids": ids("The objects. With `group` or `layer`: those too."),
                "group": group(),
                "layer": layer(),
                "move": pair("How far to move them, mm: [across, down]."),
                "rotate": {"type": "number", "description": "How far to turn them, degrees clockwise."},
                "scale": {"description": "How many times as big: a number, or [across, down] (a negative one turns them over)."},
                "about": pair("The place they're turned and resized about. The middle of them all where it isn't said."),
            }),
            needed: &[],
            design: true,
            looks: false,
            removes: false,
            run: Session::transform_objects,
        },
        Tool {
            name: "remove_objects",
            title: "Remove objects",
            description: "Takes objects out of the design. (A group that's left with nothing goes too; a layer stays.)".into(),
            arguments: json!({
                "ids": ids("The objects. With `group` or `layer`: those too."),
                "group": group(),
                "layer": layer(),
            }),
            needed: &[],
            design: true,
            looks: false,
            removes: true,
            run: Session::remove_objects,
        },
        Tool {
            name: "duplicate_objects",
            title: "Copy objects",
            description: "Copies objects. The copies are sewn last; a copy of an object in a group is in that group too.".into(),
            arguments: json!({
                "ids": ids("The objects. With `group` or `layer`: those too."),
                "group": group(),
                "layer": layer(),
                "offset": pair("How far from the first the copies are, mm. [5, 5] where it isn't said."),
            }),
            needed: &[],
            design: true,
            looks: false,
            removes: false,
            run: Session::duplicate_objects,
        },
        Tool {
            name: "reorder_objects",
            title: "Change the sewing order",
            description: "Changes the order objects are sewn in (the last is on top): one object to a place, with `id` and `to`; or all of them, with `order`.".into(),
            arguments: json!({
                "id": {"type": "integer"},
                "to": {"type": "integer", "minimum": 0, "description": "Its place in the order: 0 is sewn first."},
                "order": ids("Every object's id, in the order to sew them."),
            }),
            needed: &[],
            design: true,
            looks: false,
            removes: false,
            run: Session::reorder_objects,
        },
        Tool {
            name: "arrange_objects",
            title: "Line up or spread out objects",
            description: "Lines objects up, spreads them out evenly, or puts them in the middle of the hoop. A group moves whole, as one thing.".into(),
            arguments: json!({
                "ids": ids("The objects. With `group` or `layer`: those too. With none at all, center_in_hoop moves the whole design."),
                "group": group(),
                "layer": layer(),
                "align": {"type": "string", "enum": ["left", "center", "right", "top", "middle", "bottom"]},
                "to": {"description": "What `align` lines them up with: \"selection\" (each other), \"hoop\", or an object's id. \"selection\" where it isn't said."},
                "distribute": {"type": "string", "enum": ["lefts", "centers", "rights", "tops", "middles", "bottoms", "gaps_across", "gaps_down"]},
                "center_in_hoop": {"type": "boolean"},
            }),
            needed: &[],
            design: true,
            looks: false,
            removes: false,
            run: Session::arrange_objects,
        },
        Tool {
            name: "add_layer",
            title: "Add a layer",
            description: "Adds a layer, above the others. A layer's objects are sewn together: after those of the layers below it (and those in no layer, which come first) and before those of the layers above. get_design lists the layers bottom up, with what's in each.".into(),
            arguments: json!({
                "name": {"type": "string"},
                "objects": ids("Objects to move to it."),
                "group": group(),
            }),
            needed: &["name"],
            design: true,
            looks: false,
            removes: false,
            run: Session::add_layer,
        },
        Tool {
            name: "update_layer",
            title: "Change a layer",
            description: "Renames a layer, hides it (its objects aren't shown or sewn), locks it, or moves it among the layers, its objects with it. Only what's given changes.".into(),
            arguments: json!({
                "id": {"type": "integer", "description": "The layer's id."},
                "name": {"type": "string"},
                "hidden": {"type": "boolean"},
                "locked": {"type": "boolean"},
                "to": {"type": "integer", "minimum": 0, "description": "Its place among the layers: 0 is the bottom, sewn first."},
            }),
            needed: &["id"],
            design: true,
            looks: false,
            removes: false,
            run: Session::update_layer,
        },
        Tool {
            name: "remove_layer",
            title: "Remove a layer",
            description: "Takes a layer away. Its objects are kept, in the layer `into` or in none, unless with_objects says they go too.".into(),
            arguments: json!({
                "id": {"type": "integer", "description": "The layer's id."},
                "into": {"type": ["integer", "null"], "description": "The layer its objects go to. Left out: to no layer."},
                "with_objects": {"type": "boolean", "description": "Remove its objects too."},
            }),
            needed: &["id"],
            design: true,
            looks: false,
            removes: true,
            run: Session::remove_layer,
        },
        Tool {
            name: "move_to_layer",
            title: "Move objects to a layer",
            description: "Moves objects to a layer, on top of what's there; or out of any layer.".into(),
            arguments: json!({
                "ids": ids("The objects. With `group`: those too."),
                "group": group(),
                "layer": {"type": ["integer", "null"], "description": "The layer's id. Left out or null: out of any layer."},
            }),
            needed: &[],
            design: true,
            looks: false,
            removes: false,
            run: Session::move_to_layer,
        },
        Tool {
            name: "group_objects",
            title: "Group objects",
            description: "Makes one group of objects, to be kept and moved together. Objects already in groups bring their groups with them, whole. get_design lists the groups, with what's in each: the tools that take objects take a group's id as `group`.".into(),
            arguments: json!({
                "ids": ids("The objects: two or more, with those of `group` and `layer`."),
                "group": group(),
                "layer": layer(),
                "name": {"type": "string"},
            }),
            needed: &[],
            design: true,
            looks: false,
            removes: false,
            run: Session::group_objects,
        },
        Tool {
            name: "update_group",
            title: "Rename a group",
            description: "Gives a group another name.".into(),
            arguments: json!({
                "id": {"type": "integer", "description": "The group's id."},
                "name": {"type": "string"},
            }),
            needed: &["id", "name"],
            design: true,
            looks: false,
            removes: false,
            run: Session::update_group,
        },
        Tool {
            name: "ungroup_objects",
            title: "Undo a group",
            description: "Undoes a group: what it held is loose again, or in the group that group was in. The objects stay.".into(),
            arguments: json!({"group": {"type": "integer", "description": "The group's id."}}),
            needed: &["group"],
            design: true,
            looks: false,
            removes: false,
            run: Session::ungroup_objects,
        },
        Tool {
            name: "check_design",
            title: "Check the design",
            description: "What the design comes to when it's sewn (stitches, size, threads, cuts, thread used, time) and what's likely to go wrong: each issue with how much it matters (error: can't be sewn as it is; warning; note), the object it's about and where.".into(),
            arguments: json!({}),
            needed: &[],
            design: true,
            looks: true,
            removes: false,
            run: Session::check_design,
        },
        Tool {
            name: "preview",
            title: "Picture of the stitches",
            description: "A picture of the design as it's sewn: every stitch in its thread's color, the hoop's edge in dashes. The whole hoop, or a part of it seen closer.".into(),
            arguments: json!({
                "around": ids("Show these objects, close up."),
                "group": group(),
                "layer": layer(),
                "view": {"type": "array", "items": {"type": "number"}, "minItems": 4, "maxItems": 4, "description": "Show this part of the cloth, mm: [left, top, right, bottom]."},
                "pixels": {"type": "integer", "minimum": 256, "maximum": 2048, "description": "The picture's longer side. 1024 where it isn't said."},
                "cloth_color": {"type": "string", "description": "The cloth's color in the picture, \"#rrggbb\"."},
            }),
            needed: &[],
            design: true,
            looks: true,
            removes: false,
            run: Session::preview,
        },
        Tool {
            name: "export",
            title: "Write a machine's file",
            description: "Writes the design as the file a machine sews from. The path's ending says which: dst (Tajima, nearly every machine), exp (Melco, Bernina), pes and pec (Brother, Baby Lock), jef (Janome), vp3 (Husqvarna Viking, Pfaff), pen (Brother Skitch).".into(),
            arguments: json!({
                "path": {"type": "string", "description": "Where to write it."},
                "replace": replace,
            }),
            needed: &["path"],
            design: true,
            looks: false,
            removes: true,
            run: Session::export,
        },
        Tool {
            name: "find_thread",
            title: "Find a thread",
            description: "The spool nearest a color in each maker's chart, or in one.".into(),
            arguments: json!({
                "color": {"type": "string", "description": "\"#rrggbb\""},
                "chart": {"type": "string", "enum": ["brother", "janome", "isacord", "sulky", "robison_anton", "madeira"]},
            }),
            needed: &["color"],
            design: false,
            looks: true,
            removes: false,
            run: Session::find_thread,
        },
        Tool {
            name: "list_shapes",
            title: "List ready shapes",
            description: "The ready shapes add_shape can draw ({\"kind\": \"ready\", \"id\": …}), by group.".into(),
            arguments: json!({
                "group": {"type": "string", "enum": ["basic", "symbols", "nature", "animals", "objects", "stars", "flowers", "badges", "labels", "blobs", "abstract"]},
            }),
            needed: &[],
            design: false,
            looks: true,
            removes: false,
            run: Session::list_shapes,
        },
        Tool {
            name: "undo",
            title: "Take back the last change",
            description: "Puts the design back as it was before the last change made with these tools, and writes that to its file. Up to 30 changes can be taken back, one at a time: those made since the server started, and since any other program last changed the file.".into(),
            arguments: json!({}),
            needed: &[],
            design: true,
            looks: false,
            removes: true,
            run: Session::undo,
        },
    ]
}

/// What a tool about a design is called with, before anything else.
const DESIGN: &str = "The design: the path of its SVG file (as given to new_design or import_design).";

/// And of a host's designs.
const HOSTS_DESIGN: &str = "The design: its id, or its name where no other has it (list_designs gives both).";

/// The tools a host's designs do without: those about files, and those
/// about what only a design kept as a file has.
const OF_FILES_ONLY: [&str; 10] = [
    "import_design",
    "add_photo",
    "export",
    "add_layer",
    "update_layer",
    "remove_layer",
    "move_to_layer",
    "group_objects",
    "update_group",
    "ungroup_objects",
];

/// The tools there are: with designs kept as files, or with a host's.
fn tools(hosted: bool) -> Vec<Tool> {
    let mut tools = of_files();
    if !hosted {
        return tools;
    }
    tools.retain(|tool| !OF_FILES_ONLY.contains(&tool.name));
    for tool in &mut tools {
        let mut arguments = tool.arguments.as_object().cloned().unwrap_or_default();
        match tool.name {
            "new_design" => {
                tool.description = "Starts an empty design. Its answer says what it goes by: every other tool is called with that as `design`.".into();
                arguments.retain(|key, _| matches!(key.as_str(), "name" | "hoop"));
                arguments["name"] = json!({"type": "string", "description": "What it's called."});
                tool.needed = &["name"];
                tool.removes = false;
                tool.run = Session::start_design;
            }
            "set_design" => {
                tool.description = "Changes the design's hoop.".into();
                arguments.retain(|key, _| key == "hoop");
            }
            "list_fonts" => {
                tool.description = "The fonts there are to set words in, and which of them are single-line.".into();
                arguments.clear();
            }
            "undo" => {
                tool.description =
                    "Takes back the last change made to the design, whoever made it: an agent, or someone drawing."
                        .into();
            }
            // (A host's designs have no layers or groups to name.)
            "transform_objects" | "remove_objects" | "duplicate_objects" | "arrange_objects" | "preview" => {
                arguments.retain(|key, _| !matches!(key.as_str(), "group" | "layer"));
                for said in arguments
                    .values_mut()
                    .filter_map(|argument| argument.get_mut("description"))
                {
                    if let Some(text) = said.as_str() {
                        *said = json!(
                            text.replace(" With `group` or `layer`: those too.", "")
                                .replace(" With none at all,", " With none,")
                        );
                    }
                }
                tool.description = tool
                    .description
                    .replace(" A group moves whole, as one thing.", "")
                    .replace(" (A group that's left with nothing goes too; a layer stays.)", "");
            }
            _ => {}
        }
        tool.arguments = Value::Object(arguments);
    }
    tools.insert(
        0,
        Tool {
            name: "list_designs",
            title: "List designs",
            description: "The designs there are: what each goes by (`design`, for the other tools), its name, its hoop, how many objects are in it, and which is in front on the screen.".into(),
            arguments: json!({}),
            needed: &[],
            design: false,
            looks: true,
            removes: false,
            run: Session::list_designs,
        },
    );
    tools
}

impl Tool {
    /// Everything it's called with: its own arguments, and the design
    /// where it's about one.
    fn arguments(&self, hosted: bool) -> serde_json::Map<String, Value> {
        let mut arguments = serde_json::Map::new();
        if self.design {
            let design = if hosted { HOSTS_DESIGN } else { DESIGN };
            arguments.insert("design".into(), json!({"type": "string", "description": design}));
        }
        arguments.extend(self.arguments.as_object().cloned().unwrap_or_default());
        arguments
    }

    fn needed(&self) -> Vec<&'static str> {
        let design = self.design.then_some("design");
        design.into_iter().chain(self.needed.iter().copied()).collect()
    }
}

/// The tools as an agent is told of them, always in the one order.
/// A tool, as a person is told of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Offered {
    pub name: &'static str,
    pub title: &'static str,
    pub description: String,
}

/// The tools an agent is offered, for a person to read: with designs
/// kept as files, or with a host's.
pub fn offered(hosted: bool) -> Vec<Offered> {
    let said = |tool: Tool| Offered {
        name: tool.name,
        title: tool.title,
        description: tool.description,
    };
    tools(hosted).into_iter().map(said).collect()
}

pub fn list(hosted: bool) -> Vec<Value> {
    tools(hosted)
        .into_iter()
        .map(|tool| {
            json!({
                "name": tool.name,
                "title": tool.title,
                "description": tool.description,
                "inputSchema": {
                    "type": "object",
                    "properties": tool.arguments(hosted),
                    "required": tool.needed(),
                    "additionalProperties": false,
                },
                "annotations": {
                    "title": tool.title,
                    "readOnlyHint": tool.looks,
                    "destructiveHint": tool.removes,
                    "openWorldHint": false,
                },
            })
        })
        .collect()
}

/// Runs a tool. None: there's no tool by that name.
pub fn call(session: &mut Session, name: &str, args: &Args) -> Option<Said> {
    let hosted = session.is_hosted();
    let tool = tools(hosted).into_iter().find(|tool| tool.name == name)?;
    // An argument the tool doesn't have is a slip of the agent's: said,
    // so it isn't taken as done.
    let known = tool.arguments(hosted);
    if let Some(unknown) = args.keys().find(|key| !known.contains_key(*key)) {
        let has: Vec<&str> = known.keys().map(String::as_str).collect();
        let has = if has.is_empty() {
            "none".to_string()
        } else {
            has.join(", ")
        };
        return Some(Err(format!(
            "{name} has no argument `{unknown}`. Its arguments: {has}."
        )));
    }
    if let Some(missing) = tool
        .needed()
        .into_iter()
        .find(|key| args.get(*key).is_none_or(Value::is_null))
    {
        return Some(Err(format!("{name} needs `{missing}`.")));
    }
    Some((tool.run)(session, args))
}
