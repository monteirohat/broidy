//! The tools an agent is offered: what each is called, what it's for,
//! and what it's called with.

use crate::args::Args;
use crate::role::{self, Role};
use crate::session::{Holds, Said, Session, chart_keys};
use serde_json::{Value, json};

mod art;
mod more;
mod reshape;
mod smart;
mod window;

/// How a thread is asked for, wherever one is.
const THREAD: &str = "The thread: a color (\"#c8102e\"), or a spool of a maker's chart, by its number \
({\"chart\": \"madeira\", \"number\": \"1838\"}) or as the nearest to a color ({\"chart\": \"madeira\", \"near\": \"#c8102e\"}).";

/// How a stitch is asked for: said once, where shapes are added.
pub(crate) const STITCH: &str = "How it's sewn: {\"kind\": …} and that kind's settings. A setting left out follows the cloth. Lengths in mm, angles in degrees clockwise from level.
Along the outline:
- run: a line of stitches. length; passes (times the line is sewn, 1); bean (times each stitch is sewn, 1; 3 is a triple stitch).
- satin: a column of stitches from side to side. column: \"centerline\" (the path is its middle, `width` mm wide, 3 where it isn't said), \"rails\" (the path's two lines are its sides) or \"auto\" (a closed shape, sewn as a column along its length: lettering, strokes). spacing; style: satin, zigzag, s_stitch; pull; lean; spacing_at (0 to 0.75: where across the column `spacing` is measured, as a share of the way from the outside of each bend to the inside, fractional spacing; 0, as it is where it isn't said, the stitches are `spacing` apart along the outside of a bend and closer on the inside; further in, they're a little further apart on the outside and pile up less on the inside: 0.33 for letters and tight curves); corners (what it does at a sharp corner, or a bend too tight for it to turn round): auto (its stitches turn round it, a round corner; as it is where it isn't said), mitred (two columns that meet in a point), cut (one square against the other's side), overlap (one over the other), divided (straight pieces, one run through to the outline and the other ended on its side, a point where it meets it at a slant, each with its own stitch direction and none fanned: how lettering in satin is sewn when it's made); pattern (a satin's figure, drawn by where its needle goes down across it): wave, double_wave (two side by side), chevron, hearts, leaves, diamonds, stars; pattern_length (one repeat along the column; as suits its width, where it isn't said); pattern_margin (how far in from the sides it's drawn; where it isn't said 0.8, or three tenths of the width of a column narrower than 2.7 mm; a stitch shorter than three margins has no figure); pattern_flip (true: the figure turned to point back along the column; stars, to the column's other side); joins (of an \"auto\" one: where its columns meet, set by hand: a list of straight lines across the shape, each \"M x y L x y\" from a point of its outline to another, an end off the outline taken to the nearest point of it; the shape is cut at them and the columns of each part found, each running on a little over the joins it ends at, and where the columns of a part still meet is found in it; [] or left out: where the columns found in it meet. Lettering's are kept with the letter each is in: set again, where it was in that letter, for as long as it's the same letter in the same place).
- blanket: a line with a prong off it at each step. spacing; width; flip.
- border: the outline gone over through the same holes. length; passes (2).
- couching: a yarn laid along the line and held down by small triangles of stitches that point the way it's sewn, for a couching foot (Brother's \"Y\"), the yarn threaded through the foot by the person. spacing (from one triangle to the next, 3; sewn within 1.5 to 6); width (how far the triangles reach across the yarn, a little wider than it, 1.8; sewn within 0.8 to 4). The thread is cut and the machine stops before each line of yarn (each subpath) and before what's sewn after it, whatever is asked; it's sewn where it's listed and covers nothing; an end point on a line has that line sewn last, a closed one round from the point and an open one towards its nearer end. Of a closed outline, fill (true: the yarn is laid over what it encloses in rows a triangle's width apart, never under 1 mm, in as few lines of yarn as it can be, each shape apart a line of its own; as it comes, false, one line round the outline and one round each hole); filling it, rows: spiral (round and round following the outline, as it comes) or zigzag (back and forth in straight rows); center (true: a spiral is laid from its middle outward; as it comes, from the outline inward); corner: top_left, top_right, bottom_left or bottom_right (where a zigzag's first row begins, the rows as the angle turns them; left out, the one that lays the least yarn from one part of the shape to the next); back (true: the yarn ends beside where it began, some rows laid on the way in and the rest on the way back; as it comes it ends at the far end of its rows); angle and guide (a zigzag's rows, as a fill's: which way they run, and a line they follow, an SVG path; aim_fill sets them too). A place too narrow for rows has a line of yarn down its middle, and a part too small for that isn't sewn, which check_design says (no_room_for_yarn); the end point isn't read of a shape that's filled.
- manual: the needle goes down at each point of the path.
Over what a closed outline encloses:
- fill: rows of stitches. angle; spacing (between rows); length; pattern: plain, brick, chevron, wave, diamond, scatter; fade (-100 to 100); style: tatami (even rows and a clean edge, as it comes), natural (the needle points a little off their lines, no grain to see), fur (scattered, both ends of the rows ragged) or thread_painting (half scattered, the rows' far ends long and ragged, to run into the color beside it), which sets the four settings after this together and isn't itself kept; stagger (after how many rows the needle points line up again, 4); randomness (0 to 100: how far the needle points wander from their lines); feather (0 to 5 mm: the rows end unevenly, by up to this); edges (which ends are feathered: start, end or both, going the way the angle says); outside (true: the feathered ends go past the outline, the shape filled whole; as it comes they stop short of it; what's under the fill stays under the part every row covers); turning (true: the rows turn with a bending shape, with neither randomness nor feather); texture (a pattern worked into the rows, the needle going down wherever a row crosses one of its lines: a pattern's name from the list below, or null for none; where `length` isn't said the fill's own stitches are then twice the cloth's, so the pattern is what's seen; set further as {\"motif\": a motif's settings} or {\"sashiko\": a sashiko's}).
- contour: rings following the outline inward. spacing; length; spiral.
- ripple: open lines following the outline inward. spacing; length; spiral.
- meander: one wandering line, as quilting, in a pattern. pattern: classic (round, uneven bends that never cross; as it is where it isn't said), micro (the same, small and close), geometric (straight lines and corners), wave (waves, one line under another), loopy (small loops along the line), spiral, heart, leaf, floral, pebble, star, paisley (the line goes from one such figure to the next); scale (how large the pattern's forms are, mm); spacing (how far the line keeps from itself, one figure from the next); length; smoothness and randomness (0 to 100); rotation (degrees); seed (a whole number: another line of the same pattern); crossings (true lets the line cross itself: a figure is then closed where the line crosses at its foot; loopy does unless it's said false); padding (how far the line keeps from the shape's edge, mm). Scale, spacing, smoothness and randomness left out are the pattern's own.
- flow: strokes of running stitch, each a short line of its own with cloth showing between, as fur, hair and grass are drawn (in the app, Flow Run). pattern: fur (short strokes, a little bent, much the same way; as it is where it isn't said), hair (long strands side by side, in waves), feather (a stem through the shape with barbs leaving it to both sides: `stroke` is a barb's length and `spacing` how far apart they leave), radial (strokes out from a point, a sunburst), curly (curls, each going round where it stands: `stroke` is a curl's width), scatter (short strokes each its own way, spread evenly); seed (a whole number: other strokes of the same pattern, 1 unless said); stroke (a stroke's length, mm); spacing (between strokes, mm); angle (the way strokes go, degrees: 0 to the right, 90 down); curvature (how much a stroke bends, 0 to 100); stroke_variation, spacing_variation, curvature_variation and jitter (how unlike the strokes are in length, distance, bend and place, 0 to 100); angle_variation (degrees to either side); padding (how far strokes keep from the edge, mm; 0.3 unless said); overlap (true lets strokes cross); length (the stitch length, 2 unless said) and shortest (the shortest stitch, 0.5 unless said); passes (1 to 3: each stroke there, back, there again); connection: auto (a stroke's tip sewn across to the next one's root only where that lies along the strokes, and the thread cut between the rest: nothing lies across the strokes), jump (the needle carried with the thread uncut over every short way, to snip by hand, nothing sewn between strokes), connected (sewn across every short way inside the shape, cut otherwise: fewest cuts, and the ways show) or trim (cut after every stroke); jump (the longest way sewn across or carried, mm; 3 unless said). What gives fur, hair and scatter their way, direction: angle (the angle, everywhere; as it is where it isn't said), guides (along lines drawn over the shape, and between two a way between theirs), radial (out from a point) or boundary (along the shape's outline, its holes' too). guides: the lines, each a path as SVG says it (\"M -10 0 Q 0 -8 10 0\") in the design's millimetres, at most 12, strokes going from a line's first point to its last; never sewn; with none, the angle is the way; a feather's stem is the first of them, as much as is in the shape (with none: through the shape's middle at `angle`). centre ([x, y]: the point a radial flow goes from; the shape's middle where it isn't said); inward (true: to the point, not from it); turn (degrees strokes are turned from the way the point or the outline gives: 90 with radial goes round the point, 90 with boundary comes in from the edge). A feather's own: branch (the angle barbs leave the stem at, 10 to 90; 45 unless said), staggered (true: barbs leave by turns, each its own length; false, in pairs alike). Curls' own: turns (how many times round, 0.25 to 4; 1.25 unless said), and curvature is how far a curl winds in. A feather with connection auto or connected is sewn in one length, each barb out and back. Stroke, spacing, curvature and the variations left out are the pattern's own.
- cross: a grid of crosses. cell.
- motif: a pattern's figure repeated over the shape in a running stitch, the cloth showing between (in the app, Pattern Fill in its Motif mode). named: a pattern from the list below, which comes with its figure, how far apart its copies are and how they're laid out (a name that isn't in the list, given with a `figure`, is one of the design's own patterns, made in the app: left as it is); size (the figure's longer side); tile: [across, down], how far apart the copies are; layout: grid, brick, brick_column, hex, hex_column; angle; length; bean (times each stitch is sewn, 1; 3 and 5 are bean stitches, as a sashiko's); outline: true has the figure's copies follow the shape's outline, one after another and bent to it, in place of rows over the shape (Pattern Fill's Outline mode: tile's first number is how far apart they are). Or a figure of the engine's five in rows, motif: wave, chevron, scallop, loop, steps, with size and spacing (between rows).
- sashiko: a Japanese pattern in running stitch. pattern: asanoha, uroko, kikko, igeta, sayagata, seigaiha, amime, shippo, yabane, tatewaku; size; angle; bean; band: mm, sewn only that far in from the shape's outline, a band along it (Pattern Fill's Outline mode).
- tartan: woven stripes. sett: [{\"color\": \"#rrggbb\", \"width\": 4}, …], or a ready-made sett by its name, its stripes in the object's thread where they're of it: gingham (the thread and white, 3 mm each), buffalo_check (red and black, 10 mm each), windowpane (panes of the thread, thin white lines), tattersall (lines of the thread and red by turns on white), pinstripe (thin white lines on the thread, one way), awning_stripe (the thread and white, 6 mm each, one way), which sets one_way too unless it's said with it, and isn't itself kept; one_way (true: the stripes are bands one way only, across the shape at the angle, their rows as close as a fill's; as it comes they cross both ways, a check); angle; spacing.
- applique: cloth sewn on: a placement line, a tack-down and a satin cover, the machine stopping between. width; spacing; position: how much of the cover is inside the piece's edge, % (50 unless said, sewn no further than keeps the edge and the tack-down covered).";

/// The engine's patterns, as a motif's `named` and a fill's `texture`
/// ask for them: by folder, each by its name.
fn patterns_said() -> String {
    use broidy_engine::patterns::{Folder, in_folder};
    let folders: Vec<String> = Folder::ALL
        .into_iter()
        .map(|folder| {
            let names: Vec<&str> = in_folder(folder).map(|pattern| pattern.name).collect();
            format!("{}: {}", folder.name(), names.join(", "))
        })
        .collect();
    format!(
        "The patterns, by name: {}. Those of sashiko are sewn in a running stitch as the sashiko kind, and worked into a fill as its texture.",
        folders.join("; ")
    )
}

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
    /// Where it's offered.
    at: At,
    run: fn(&mut Session, &Args) -> Said,
}

/// Where a tool is offered: with designs kept as files, and with which
/// of the hosts that keep designs of their own (see [`Holds`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum At {
    /// Wherever the designs are.
    All,
    /// With designs kept as files alone: a host has its own way.
    OwnFiles,
    /// Where an agent names files by their paths: with designs kept as
    /// files, and with a host on a computer whose files it can name.
    Files,
    /// Where the whole of a design is held, as the engine has it.
    Whole,
    /// Where the designs have layers and groups to name.
    Arranged,
    /// With a host's designs alone.
    Hosts,
    /// Where both are so: the whole of a design, and files to name.
    WholeFiles,
    /// With a host that opens and saves files.
    HostsFiles,
    /// With a host that has objects picked on its screen.
    Picks,
    /// Where a design is held whole and has groups: smart objects, each
    /// a group that keeps what it's made from.
    Smart,
    /// With a host that has a window to show a lesson in.
    Window,
}

impl At {
    fn offered(self, host: Option<Holds>) -> bool {
        match (self, host) {
            (At::All, _) => true,
            (At::OwnFiles | At::Files | At::Whole | At::WholeFiles | At::Arranged | At::Smart, None) => true,
            (At::Hosts | At::HostsFiles | At::Picks | At::Window, None) => false,
            (At::OwnFiles, Some(_)) => false,
            (At::Hosts, Some(_)) => true,
            (At::Files | At::HostsFiles, Some(holds)) => holds.files,
            (At::Whole, Some(holds)) => holds.whole,
            (At::WholeFiles, Some(holds)) => holds.whole && holds.files,
            (At::Arranged, Some(holds)) => holds.arranged,
            (At::Picks, Some(holds)) => holds.picks,
            (At::Smart, Some(holds)) => holds.whole && holds.arranged,
            (At::Window, Some(holds)) => holds.window,
        }
    }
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

/// Every tool there is, wherever it's offered, as it's told of with
/// designs kept as files.
fn every() -> Vec<Tool> {
    let mut every = first();
    every.extend(reshape::tools());
    let of = |tool: &str, argument: &str| {
        let found = every.iter().find(|there| there.name == tool);
        found.map_or(Value::Null, |tool| tool.arguments[argument].clone())
    };
    let (fabric, replace) = (of("new_design", "fabric"), of("new_design", "replace"));
    every.extend(more::tools(&fabric, &replace));
    every.extend(art::tools());
    every.extend(smart::tools());
    every.extend(window::tools());
    every
}

/// The tools for a design and what's in it, object by object.
fn first() -> Vec<Tool> {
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
    let thread = json!({"description": format!("{THREAD} Charts: {}.", chart_keys().join(", "))});
    let stitch = |what: &str| json!({"type": "object", "description": what});
    vec![
        Tool {
            name: "list_designs",
            title: "List designs",
            description: "The designs there are: what each goes by (`design`, for the other tools), its name, its hoop, how many objects are in it, and which is in front on the screen.".into(),
            arguments: json!({}),
            needed: &[],
            design: false,
            looks: true,
            removes: false,
            at: At::Hosts,
            run: Session::list_designs,
        },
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
            at: At::All,
            run: Session::new_design,
        },
        Tool {
            name: "import_design",
            title: "Make a design of a drawing or a machine's file",
            description: "Makes a design of a file that isn't one: an SVG drawing becomes a design made of its shapes (a wide stroke a satin, a thin one a running stitch, a filled shape a fill; words in a font of single lines a running stitch along their strokes, as add_text sews them, however few and straight); a machine's file (dst, exp, pes, pec, jef, vp3, pen, zhs) becomes its stitches, to move, recolor and reorder, in the threads it names; an EXP names none, and is in the colors and spools of the thread list beside it, the .inf of its name that export writes with it (or in capitals, .INF), and in stand-in colors without one, or one that can't be read, as a DST is; a VP3 that holds several designs becomes all of them, each where the file puts it, each a group of its own in `groups` (\"Design 1\", \"Design 2\"… by its number in the file) to move apart with transform_objects; one that ends before it should (a download that stopped part way) is made of the stitches it has, and `left_out` says it ends early. The file it's made from is left as it is.".into(),
            arguments: json!({
                "from": {"type": "string", "description": "The drawing or machine's file to make it of."},
                "design": {"type": "string", "description": "Where to keep the design: a path ending in .svg."},
                "replace": replace,
            }),
            needed: &["from", "design"],
            design: false,
            looks: false,
            removes: true,
            at: At::OwnFiles,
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
            at: At::All,
            run: Session::get_design,
        },
        Tool {
            name: "set_design",
            title: "Change design settings",
            description: "Changes what holds for the whole design: its name, hoop, cloth, machine and settings. Only what's given changes.".into(),
            arguments: json!({
                "name": {"type": "string"},
                "author": {"type": "string"},
                "notes": {"type": "string"},
                "hoop": hoop,
                "fabric": fabric,
                "machine": {"type": ["string", "null"], "description": "The machine it's made for, by its id (list_machines says which there are); null for any. Its hoop is then the machine's (kept, where the machine has one that size and there's something drawn) and its shortest stitch the machine's, where it asks for one. A `hoop` given too is the hoop."},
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
            at: At::All,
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
`center` is [0, 0] where it isn't said. \
Of the shapes downloaded in the app (list_shapes, `downloaded`): an outline is as a ready one; \
a drawing of lines (`lines`) is its lines, sewn where they're drawn (manual, unless `stitch` says), \
at the size it was drawn or nine tenths of the hoop where that's too big, unless `size` says; \
an emblem (`emblem`) is its circles and ring in satin and its words on their arcs, \
`text` (\"YOUR TEXT\" where it isn't said) in `font` (bold), seven tenths of the hoop across unless `size` says, \
grouped: `stitch` is passed over.",
                },
                "stitch": stitch(&format!("{STITCH}\n{} Needed, but for a drawing of lines or an emblem downloaded in the app.", patterns_said())),
                "thread": thread,
                "name": {"type": "string", "description": "What to call it."},
            }),
            needed: &["shape", "thread"],
            design: true,
            looks: false,
            removes: false,
            at: At::All,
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
            at: At::All,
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
            at: At::Files,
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
            at: At::All,
            run: Session::list_fonts,
        },
        Tool {
            name: "get_object",
            title: "Describe an object",
            description: "Everything about one object: its outline (SVG path data, mm), its stitch and every setting, its thread, its lettering, how many stitches it has. Of an object sewn in more than one part (a letter in satin: its columns), `parts` is a place on each, in the order they're sewn: where two meet, the one sewn later lies over the other, and update_object's `order` says which. Of a regular polygon or a star (as add_shape draws them, moved, turned or resized), `regular` says what it is: {\"sides\", \"radius\"}, or {\"points\", \"outer\", \"inner\"}, mm; update_object sets them.".to_string() + SMART_SAID,
            arguments: json!({
                "id": {"type": "integer"},
                "outline": {"type": "boolean", "description": "Its outline in full, however long it is (lettering's and a machine file's are long)."},
            }),
            needed: &["id"],
            design: true,
            looks: true,
            removes: false,
            at: At::All,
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
                "start": {"type": ["array", "null"], "items": {"type": "number"}, "description": "Where its sewing starts, [x, y] in mm: taken to the nearest place on its outline. null leaves it to the plan, which starts nearest where the needle is."},
                "end": {"type": ["array", "null"], "items": {"type": "number"}, "description": "Where its sewing ends, [x, y] in mm, so what's sewn next is near: taken to the nearest place on its outline. null leaves it to the plan."},
                "order": {"type": ["array", "null"], "items": {"type": "array", "items": {"type": "number"}}, "description": "The order its parts are sewn in, of an object sewn in more than one (get_object's `parts`): a list of places [x, y] in mm, each naming the part whose thread is nearest it (within 2 mm). The parts named are sewn one after another as they're named, a later one over an earlier where they meet; parts not named are left to the plan. null leaves them all to the plan."},
                "trim_before": {"type": "boolean", "description": "Cut the thread before it, however near the one before ends."},
                "trim_after": {"type": "boolean", "description": "Cut the thread after it, however near the next is (set_after says the rest of what the thread can do after it)."},
                "stop_after": {"type": "boolean", "description": "Pause the machine after it."},
                "keep": {"type": "boolean", "description": "Sewn whole even where a later fill covers it."},
                "sides": {"type": "integer", "description": "Of a regular polygon or a star (get_object's `regular`): how many sides it has, 3 to 20. It's made again about its middle, as large, turned the same way and its corners as round; a star is made a polygon, a corner where each point was. Not with `points` or `inner`."},
                "points": {"type": "integer", "description": "Of a star or a regular polygon (get_object's `regular`): how many points it has, 3 to 30, made again as `sides` is; a polygon is made a star, a point where each corner was, its notches half way out unless `inner` says."},
                "inner": {"type": "number", "description": "Of a star, or a regular polygon to be made one: how far out its notches are from its middle, mm, a tenth to nine tenths of how far out its points are (a polygon's corners)."},
            }),
            needed: &["id"],
            design: true,
            looks: false,
            removes: false,
            at: At::All,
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
            at: At::All,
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
            at: At::All,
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
            at: At::All,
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
            at: At::All,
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
            at: At::All,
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
            at: At::Arranged,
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
            at: At::Arranged,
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
            at: At::Arranged,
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
            at: At::Arranged,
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
            at: At::Arranged,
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
            at: At::Arranged,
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
            at: At::Arranged,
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
            at: At::All,
            run: Session::check_design,
        },
        Tool {
            name: "preview",
            title: "Picture of the stitches",
            description: format!(
                "A picture of the design as it's sewn: every stitch a line in its thread's color {} mm wide, as wide as thread lies on the cloth and as the person sees it in the app (what shows between a fill's rows is cloth they see too), the hoop's edge in dashes. The whole hoop, or a part of it seen closer. With `references`, the pictures laid on the design to draw over are under the stitches: the way to look at a picture the person gave, and to see how what's sewn sits on it.",
                broidy_engine::plan::THREAD_WIDTH
            ),
            arguments: json!({
                "around": ids("Show these objects, close up."),
                "group": group(),
                "layer": layer(),
                "view": {"type": "array", "items": {"type": "number"}, "minItems": 4, "maxItems": 4, "description": "Show this part of the cloth, mm: [left, top, right, bottom]."},
                "pixels": {"type": "integer", "minimum": 256, "maximum": 2048, "description": "The picture's longer side. 1024 where it isn't said."},
                "cloth_color": {"type": "string", "description": "The cloth's color in the picture, \"#rrggbb\"."},
                "references": {"type": "boolean", "description": "Show the pictures laid on the design (add_reference, or ones the person laid there) under the stitches, as they lie. Not shown where it isn't said."},
            }),
            needed: &[],
            design: true,
            looks: true,
            removes: false,
            at: At::All,
            run: Session::preview,
        },
        Tool {
            name: "density_map",
            title: "Where the thread is heavy",
            description: "Where the design is heavy with thread. A picture of the cloth, each place in a color by how much thread there is in the square millimetre round it: pale with little, darker with more, dark red from 20 mm, where stitching is too dense to sew well (a layer of fill or satin is about 5); a ring is round the heaviest place, and the hoop's edge is in dashes. And in words: the heaviest place, how much thread is there and which object has the most of it, and how much of the sewn cloth is in each band of the colors. The whole hoop, or a part of it seen closer.".into(),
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
            at: At::All,
            run: Session::density_map,
        },
        Tool {
            name: "export",
            title: "Write a file of the design",
            description: "Writes the design as a file: the one a machine sews from, or one to go with it. The path's ending says which. A machine's: dst (Tajima, nearly every machine), exp (Melco, Bernina; its threads go in an .inf beside it), pes and pec (Brother, Baby Lock), jef (Janome), vp3 (Husqvarna Viking, Pfaff), pen (Brother Skitch). To go with it: html (the production worksheet, a page to print: the design's picture, its size, stitches and time, and each thread in the order it's sewn), pdf (the same worksheet, ready to print; or, with `template`, the placement template instead: one page to print at actual size and lay on the cloth to put the hoop by, with the design, an outline round it to cut along (round the outside of each piece: not round a hole, nor round what's in one), a cross through its middle and rulers as long as the design to check the printing against; a design too large for the paper isn't made smaller, and it's said, with the narrower margin or the other paper that would fit; one larger than either paper at any margin is printed on several pages to cut and tape together, with `template`'s `pages` at \"several\", and how many it takes is said where it isn't asked), png (a picture of the stitches), svg (a copy of the design itself), zip (everything in one archive: a file for every make of machine, the worksheet both ways, a picture and a note; with `hoops`, the design in several sizes instead, to hand over or to sell: for each hoop, the design made as large as goes in it with 2 mm to spare, upright or across it, its stitches worked out again for that size and not stretched, that size's files in a folder of its own, and what's likely to go wrong at each size said in the answer. The design itself stays as it is). A design with more threads than a machine's file lists (256 for pes and pec, 255 for vp3, a stop counting as one more) isn't written as that file, and it's said why; the zip leaves such a file out, and its note says so.".into(),
            arguments: json!({
                "path": {"type": "string", "description": "Where to write it."},
                "replace": replace,
                "chart": {"type": "string", "enum": chart_keys(), "description": "For the worksheet (html, pdf, zip): the maker's chart its threads are named from. Brother's where it isn't said."},
                "paper": {"type": "string", "enum": ["a4", "letter"], "description": "For the worksheet and the placement template: the paper it's laid out for. a4 where it isn't said."},
                "template": {"type": "object", "description": "For pdf: write the placement template, not the worksheet. {} for it as it is at first.", "properties": {
                    "shape": {"type": "string", "enum": ["contour", "rectangle"], "description": "The outline round the design: its own contour, or a rectangle with rounded corners. contour where it isn't said."},
                    "margin": {"type": "number", "minimum": 0, "maximum": 20, "description": "How far the outline is from the stitches, mm. 2 where it isn't said."},
                    "color": {"type": "boolean", "description": "The design in its threads' colors; false: a grey shape, for a printer with black alone. true where it isn't said."},
                    "pages": {"type": "string", "enum": ["one", "several"], "description": "one: a single page, refused where the design is larger than either paper at any margin. several: there, as many pages of the paper as it takes (at most 100), each going 10 mm over the next, named A1, A2, B1... with a map, to cut along their solid lines and tape on the dotted lines with their names; a design that fits one page is still one. one where it isn't said."},
                }},
                "pixels": {"type": "integer", "minimum": 256, "maximum": 4096, "description": "For png: the picture's longer side. 2048 where it isn't said."},
                "hoops": {"type": "array", "minItems": 1, "maxItems": 12, "items": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2}, "description": "For zip: the hoops to make the design for, each [width, height] in mm, as hoops are said (upright): [[100, 100], [130, 180], [160, 260]] are the 4x4, 5x7 and 6x10 most designs are sold in."},
            }),
            needed: &["path"],
            design: true,
            looks: false,
            removes: true,
            at: At::Files,
            run: Session::export,
        },
        Tool {
            name: "find_thread",
            title: "Find a thread",
            description: "The spool nearest a color in each maker's chart, or in one.".into(),
            arguments: json!({
                "color": {"type": "string", "description": "\"#rrggbb\""},
                "chart": {"type": "string", "enum": chart_keys()},
            }),
            needed: &["color"],
            design: false,
            looks: true,
            removes: false,
            at: At::All,
            run: Session::find_thread,
        },
        Tool {
            name: "list_shapes",
            title: "List ready shapes",
            description: "The ready shapes add_shape can draw ({\"kind\": \"ready\", \"id\": …}), by group; and, in the app, the ones downloaded there from the catalog (`downloaded`), each with its name, its group in the catalog and its kind: `outline`, `emblem`, or `lines` (with `drawn_size`, mm).".into(),
            arguments: json!({
                "group": {"type": "string", "enum": ["basic", "symbols", "nature", "animals", "objects", "stars", "flowers", "badges", "labels", "blobs", "abstract", "downloaded"]},
            }),
            needed: &[],
            design: false,
            looks: true,
            removes: false,
            at: At::All,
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
            at: At::All,
            run: Session::undo,
        },
        Tool {
            name: "redo",
            title: "Make the change taken back again",
            description: "Makes the change last taken back by undo again, and writes that to the design's file. Only until something else is changed: then there's nothing to make again.".into(),
            arguments: json!({}),
            needed: &[],
            design: true,
            looks: false,
            removes: false,
            at: At::Whole,
            run: Session::redo,
        },
        Tool {
            name: "list_machines",
            title: "List machines",
            description: "The embroidery machines a design can be made for (set_design's `machine`): each with its id, maker and name, the hoops it sews in (the first is its usual one), the file it reads and, where it asks for one, its shortest stitch. In alphabetical order, the makers and each one's machines.".into(),
            arguments: json!({
                "brand": {"type": "string", "description": "Only this maker's: \"Brother\", \"Janome\"… Left out: the makers there are, and how many machines each has."},
            }),
            needed: &[],
            design: false,
            looks: true,
            removes: false,
            at: At::Whole,
            run: Session::list_machines,
        },
        Tool {
            name: "open_design",
            title: "Open a file as a design",
            description: "Opens a file in the app, as a design of its own beside the others: a Broidy design (SVG), an SVG drawing (made a design of its shapes) or a machine's file (dst, exp, pes, pec, jef, vp3, pen, zhs: its stitches, to move, recolor and reorder, in the threads it names; an EXP, which names none, in the colors and spools of the .inf of its name beside it, and in stand-in colors without one; one that ends before it should is opened with the stitches it has, and `left_out` says it ends early). One that's open already isn't opened twice. Its answer says what the design goes by.".into(),
            arguments: json!({
                "path": {"type": "string", "description": "The file to open."},
            }),
            needed: &["path"],
            design: false,
            looks: false,
            removes: false,
            at: At::HostsFiles,
            run: Session::open_design,
        },
        Tool {
            name: "save_design",
            title: "Save the design to its file",
            description: "Saves the design as it is to its file: the SVG it was opened from or last saved to. With `path`, to that file, which is its file from then on (a design never saved, or opened from a machine's file, has none until it's given one).".into(),
            arguments: json!({
                "path": {"type": "string", "description": "Where to save it: a path ending in .svg. Left out: its own file."},
                "replace": replace,
            }),
            needed: &[],
            design: true,
            looks: false,
            removes: true,
            at: At::HostsFiles,
            run: Session::save_design,
        },
        Tool {
            name: "get_selection",
            title: "What's picked on the screen",
            description: "The objects the person has picked in the design, on the app's screen: their ids in sewing order, and each in a line. None, where nothing's picked.".into(),
            arguments: json!({}),
            needed: &[],
            design: true,
            looks: true,
            removes: false,
            at: At::Picks,
            run: Session::get_selection,
        },
        Tool {
            name: "select_objects",
            title: "Pick objects on the screen",
            description: "Picks objects in the design on the app's screen, and nothing else: to show the person which are meant. With none, nothing's picked. Nothing of the design changes.".into(),
            arguments: json!({
                "ids": ids("The objects to pick."),
            }),
            needed: &["ids"],
            design: true,
            looks: false,
            removes: false,
            at: At::Picks,
            run: Session::select_objects,
        },
    ]
}

/// What get_object says of a smart object, where there are any.
const SMART_SAID: &str = " Of a part of a smart object (a flower, an eye or a pair of eyes), `smart` says what it is (\"flower\", \"eye\"), with its `part` and what that is set as (`flower` or `eye`, as update_flower and update_eye take them; of a pair whose eyes aren't linked, its left eye's as `left_eye` too). Given a smart object's group's id in place of an object's, it says it whole: its settings, the preset (and a flower's palette) it's set as, its parts and how many stitches it has; of an ordinary group, that it's a group.";

/// What a tool about a design is called with, before anything else.
const DESIGN: &str = "The design: the path of its SVG file (as given to new_design or import_design).";

/// And of a host's designs.
const HOSTS_DESIGN: &str = "The design: its id, or its name where no other has it (list_designs gives both).";

/// The tools there are: with designs kept as files (None), or with a
/// host's, as far as its designs hold (see [`Holds`]).
fn tools(host: Option<Holds>, role: Option<Role>) -> Vec<Tool> {
    let mut tools = every();
    tools.retain(|tool| tool.at.offered(host) && role::offered(role, tool.name));
    let Some(holds) = host else {
        return tools;
    };
    for tool in &mut tools {
        let mut arguments = tool.arguments.as_object().cloned().unwrap_or_default();
        match tool.name {
            "new_design" => {
                tool.description = "Starts an empty design. Its answer says what it goes by: every other tool is called with that as `design`.".into();
                arguments.retain(|key, _| matches!(key.as_str(), "name" | "hoop") || (holds.whole && key == "fabric"));
                arguments["name"] = json!({"type": "string", "description": "What it's called."});
                tool.needed = &["name"];
                tool.removes = false;
                tool.run = Session::start_design;
            }
            "new_swatch" => {
                tool.description = tool.description.replace(", kept as an SVG file:", ":");
                arguments.retain(|key, _| key == "fabric");
                tool.needed = &[];
                tool.removes = false;
            }
            "set_design" if !holds.whole => {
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
            "get_object" if !At::Smart.offered(Some(holds)) => {
                tool.description = tool.description.replace(SMART_SAID, "");
            }
            "redo" => {
                tool.description =
                    "Makes the change last taken back again, whoever took it back: only until something else is changed."
                        .into();
            }
            _ => {}
        }
        // (Where a host's designs have no layers or groups to name. The
        // shapes' groups are another thing.)
        if !holds.arranged && tool.name != "list_shapes" {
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
        tool.arguments = Value::Object(arguments);
    }
    tools
}

impl Tool {
    /// Everything it's called with: its own arguments, and the design
    /// where it's about one.
    fn arguments(&self, hosted: bool) -> serde_json::Map<String, Value> {
        // (`hosted`: the designs are a host's, and go by what it says.)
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
/// kept as files, or with those of a host that holds the least.
pub fn offered(hosted: bool) -> Vec<Offered> {
    offered_with(hosted.then(Holds::default))
}

/// The tools an agent is offered, for a person to read: with designs
/// kept as files (None), or with a host's that hold this much.
pub fn offered_with(host: Option<Holds>) -> Vec<Offered> {
    let said = |tool: Tool| Offered {
        name: tool.name,
        title: tool.title,
        description: tool.description,
    };
    tools(host, None).into_iter().map(said).collect()
}

/// The names of the tools one of an app's own two agents is offered,
/// with designs that hold this much.
pub fn offered_to(host: Holds, role: Role) -> Vec<&'static str> {
    tools(Some(host), Some(role)).iter().map(|tool| tool.name).collect()
}

/// Every tool's name, wherever and to whomever it's offered.
#[cfg(test)]
pub(crate) fn names() -> Vec<&'static str> {
    every().iter().map(|tool| tool.name).collect()
}

pub fn list(host: Option<Holds>, role: Option<Role>) -> Vec<Value> {
    let hosted = host.is_some();
    tools(host, role)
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
    let (holds, role) = (session.holds(), session.role());
    let Some(tool) = tools(holds, role).into_iter().find(|tool| tool.name == name) else {
        // A tool that's the other agent's, of an app's own two: said,
        // with what this one does in its place.
        if let Some(role) = role
            && !role.has(name)
            && every().iter().any(|tool| tool.name == name)
        {
            return Some(Err(role.refusal(name)));
        }
        if name == role::CARD && role.is_none() {
            return Some(Err(format!(
                "{name} is for the agent in Broidy's own Agent panel, which asks the person there. Ask them in your own words."
            )));
        }
        // A lesson is asked for by name where there's no window to
        // show it in: said, so the agent tells it in words.
        return matches!(name, "teach" | "gui_guide" | "reference_shapes" | role::CARD).then(|| {
            Err(format!(
                "{name} is for Broidy's own window, and there's none here: this server keeps designs as files. Tell the person the steps in words, or have them start the MCP server in the Broidy app and connect to that."
            ))
        });
    };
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
    // While a lesson has the window, the design is the lesson's: a
    // tool that only looks is answered, and told so; one that changes
    // it isn't run.
    let lesson = (tool.at != At::Window).then(|| session.lesson()).flatten();
    match lesson {
        Some(playing) if !tool.looks => Some(Err(format!(
            "{playing} The design is the lesson's until it's been shown: {name} wasn't done. Call it again once the lesson is over."
        ))),
        Some(playing) => Some((tool.run)(session, args).map(|mut said| {
            let note = format!(
                "{playing} Nothing needs to be waited for or checked meanwhile: how it went is in gui_guide's `screen` topic."
            );
            said.push(json!({"type": "text", "text": note}));
            said
        })),
        None => Some((tool.run)(session, args)),
    }
}
