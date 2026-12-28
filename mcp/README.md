# broidy-mcp

Broidy's embroidery tools for an agent: a [Model Context Protocol](https://modelcontextprotocol.io)
server over the engine. An agent draws a design, has it checked, looks at
its stitches and writes the file a machine sews from.

## Building

```sh
cargo build --release -p broidy-mcp
```

The program is `target/release/broidy-mcp`. It stands alone: the engine and
Broidy's own fonts are in it.

## Connecting an agent

The server speaks over its standard input and output, so an agent's program
starts it. With Claude Code:

```sh
claude mcp add broidy -- /path/to/broidy-mcp
```

Anywhere a server is set up as a command (Claude Desktop, and others):

```json
{ "mcpServers": { "broidy": { "command": "/path/to/broidy-mcp" } } }
```

## How it works

- **A design is an SVG file.** `new_design` starts one, and `import_design`
  makes one of a drawing or of a machine's file. Every other tool is called
  with that file's path as `design`, and writes each change to it at once.
  The server holds nothing an agent has to know of: the file is the design,
  and any program that opens SVG can open it.
- **Millimetres, from the middle of the hoop**: x to the right, y down.
  Angles are degrees clockwise.
- **Objects are sewn in the order they're listed**, the last on top.
- **A group or a layer stands for its objects.** The tools that take
  objects' ids (move, remove, copy, line up, group, preview) take a group's
  id as `group` and a layer's as `layer` too, alone or with ids.
- **What can't be done is said**, in words the agent can act on, and changes
  nothing.

## Tools

| tool | what it does |
|------|--------------|
| `new_design` | starts an empty design: its file, hoop and cloth |
| `new_swatch` | starts a design that's a swatch for a cloth: what comes out differently from cloth to cloth, to sew and measure |
| `import_design` | makes a design of an SVG drawing (its words in a font of single lines sewn along their strokes, however few and straight, as `add_text` sews them, since 0.3.16; before, a lone I or hyphen, filled, made no design at all, and other words in such a font fills with nothing in them), or of a machine's file (dst, exp, pes, pec, jef, vp3, pen, zhs) in the threads it names, each object's `spool` the one the file names its thread as, where it names one: a VP3 in each thread's block (what `export` writes there), a PES of version 5 or later in its list of threads, a ZHS in its list (since 0.3.16 for a VP3 and a PES; before, their threads were colors alone); an EXP, which names none, is in the colors and spools of the `.inf` of its name beside it (what `export` writes with one, or in capitals, `.INF`), as the desktop app opens it, and in stand-in colors without one, or one that can't be read (since 0.3.16; before, always in stand-ins); a VP3 that holds several designs is made of every one of them, each where the file puts it and sewn one after another with a change of thread between them, each a group of its own in `groups`, `"Design 1"`, `"Design 2"`… by its number in the file, to move apart with `transform_objects` (since 0.3.16; before, of the first alone); one that ends early is made of the stitches it has, and `left_out` says so |
| `get_design` | the design in brief: hoop, cloth, threads, each object with its bounds and stitches, the pictures laid to draw over |
| `set_design` | its name, hoop, cloth, machine and settings |
| `list_machines` | the machines a design can be made for, by maker: each one's hoops, file and shortest stitch |
| `add_shape` | a rectangle, ellipse, circle, polygon, star, line, SVG path or ready shape, and how it's sewn; in the app, a shape downloaded there too, added as its gallery adds it (a drawing of lines sewn where it's drawn, an emblem with its words) |
| `add_text` | lettering: level, round an arc or along a line |
| `add_photo` | a picture (PNG, JPEG, BMP, GIF) sewn from its light and dark, in rows or in one wandering line |
| `get_object` | everything about one object; for a regular polygon or a star, known by its outline, what it is (`regular`: its `sides` and `radius`, or its `points`, `outer` and `inner`, in mm); of a flower's part, the flower it's a part of, and given a flower's group's id, the flower whole (since 0.3.16); the same of an eye and a pair of eyes (since 0.4.0) |
| `update_object` | its stitch, thread, outline, words, where its sewing starts and ends (`start`, `end`: taken to the nearest place on its outline, or null for the plan's), what the thread does round it, and a polygon's sides or a star's points and inner radius set again (`sides` 3 to 20; `points` 3 to 30, `inner` in mm), the outline made again about its middle; a polygon given `points` or `inner` is made a star (its inner radius half its outer where `inner` isn't given), and a star given `sides` a polygon (`sides` with `points` or `inner` is refused) |
| `transform_objects` | moves, turns, resizes |
| `remove_objects`, `duplicate_objects`, `reorder_objects`, `arrange_objects` | what they say |
| `add_layer`, `update_layer`, `remove_layer`, `move_to_layer` | layers: what's sewn before what, hidden or locked together |
| `group_objects`, `update_group`, `ungroup_objects` | groups: what's kept together |
| `combine_shapes` | shapes made into others, as a pathfinder does: unite, minus front, minus back, intersect, exclude, divide, trim, merge, crop, outline; and, as the app's Path panel does, division (those behind cut in pieces by the one in front), cut path (outlines and lines cut by the front shape's outline), combine (all as one object drawn with the lines of them all) |
| `cut_objects`, `build_shape` | a knife drawn across shapes and lines; the parts shapes' outlines cut the cloth into made one shape, or taken away |
| `add_border`, `add_outline`, `offset_objects` | a border round an object's stitches, its own outline sewn as a line (each named as a new object of its stitch is, "Border 2"), a copy bigger or smaller all round |
| `round_corners`, `smooth_objects`, `distort_objects`, `clean_up` | outlines put right: corners taken off (every one, or with `corners` those alone: each a place `[x, y]`, the corner nearest it of all the objects', or a whole number, each object's corner of that number along its outline from 0; two taken off at the ends of one line share it half each, and one beside a corner that isn't has that line to its end), lines smoothed, pulled out of shape (free, pucker and bloat, roughen, tweak, twist, zigzag), and a design cleared of specks and points it doesn't need |
| `join_objects`, `break_apart` | two lines joined by their nearest ends (or one closed); an object taken apart into its pieces, the lines it's drawn with, its satin columns, or an appliqué's steps |
| `narrow_to_satin`, `outline_stroke` | a shape drawn in where it's too wide for satin; a line made the shape it covers |
| `text_to_shapes`, `adjust_text` | lettering made shapes (and words again); its case, and the room before single characters |
| `get_stitches`, `set_stitches` | an object's needle points read, and set by hand (or given back to the engine) |
| `add_reference`, `remove_reference`, `trace_reference` | a picture laid on the page to draw over, and made shapes to sew: a fill for each color, lines where it's narrow |
| `simplify_design`, `fit_in_hoop`, `repeat_objects` | the whole design in fewer threads, without what's too small, its lines joined and shapes united; fitted to its hoop; objects repeated in a row, a ring or a spiral, or laid out as the app's Repeat tool does (`layout`: a row with a gap and a turn, a ring of as many as go round, a kaleidoscope, a mirror at a distance); a copy follows what it's a copy of (`copy_of`) unless `follow` is false |
| `aim_fill`, `use_as_motif` | which way a fill's rows run: an angle, an arc, a peak, a wave, along its shape or a line of one's own; a drawing made the motif of a shape |
| `erase`, `snip` | what an eraser goes over rubbed out; an outline cut at a place, as scissors do. A satin column between two sides (`"column": "rails"`) is cut across both sides at once, as the app does since 0.3.16: `snip` anywhere between its sides cuts it into two columns and answers `cut_across` (the cut's two ends), and `erase` takes out each stretch it goes right across, a column left either side, a graze of one side leaving it as it is; a rung goes with the piece it crosses, one at the cut goes. A shape sewn in satin columns found in it keeps each join set by hand with the piece it's in |
| `set_after` | what the thread does after an object: cut, carried, sewn on to the next (by a way of one's own), the machine stopped, or left to the plan again (`planned`) |
| `measure` | from one place to another: how far, the angle, across and down, its ends taken to the design's points where asked |
| `check_design` | stitches, size, threads, time, and what's likely to sew badly |
| `preview` | a picture of the stitches: the whole hoop, or a part seen closer; with `references`, over the pictures laid on the design to draw over |
| `density_map` | where the thread is heavy: a picture of the cloth in a color by how much thread there is round each place, a ring round the heaviest, and in words where that is, how much, whose object, and how much of what's sewn is how heavy |
| `export` | a file of the design, by its path's ending: a machine's (dst, exp, pes, pec, jef, vp3, pen), the production worksheet (html, pdf), the placement template (pdf with `template`: one page to print at actual size and lay on the cloth to put the hoop by, the design with an outline round it, its own contour or a rectangle, so far from the stitches, the contour round the outside of each piece alone, not round a hole nor round what's in one, a cross through its middle and rulers as long as the design; on `paper`, turned on its side where the design needs it, and not written where the design is larger than the paper, the error then saying what would fit: the widest narrower `margin`, in steps of 0.5 mm, the other `paper` at that margin or a narrower one, or that it's larger than either paper at any margin and how many pages it takes; with `pages` at `"several"`, one larger than either paper at any margin is written on as many pages of `paper` as it takes, at most 100, upright or on their side whichever are fewer, each going 10 mm over the next, named by its row's letter and column's number (A1, A2, B1…), with a map of them, a solid line to cut along and a dotted one, named, where the next is taped, pages with nothing of the design on them left out, and the answer saying how many there are, how they're laid and which are printed and which left out; a design that fits one page is that page whatever `pages` is), a picture (png), the drawing (svg), or all of them as one archive (zip; with `hoops`, the design in several sizes instead: for each hoop, as large as goes in it with 2 mm to spare, its stitches worked out again, that size's files in a folder of its own, and what's likely to go wrong at each size said in the answer). A machine's file that can't hold the design (more threads than it lists: 256 for pes and pec, 255 for vp3, a stop counting as one more) isn't written, and it's said why; the archive leaves it out, and its note says so. A vp3 names each thread that's a spool in its block, its chart, number and name, so `import_design` makes a design of it in the same spools (since 0.3.16; before, every thread was named by its color's code alone); a thread of no spool is written as before. A pes is written as version 1, which names no thread |
| `list_art_styles`, `get_art_style` | the styles of art there are guides to drawing in for embroidery (flat design, monoline, silhouette, minimalist, cute cartoon, kawaii, geometric, paper cut, vintage botanical), and a style's guide: how a drawing is made that sews cleanly, then what makes the style. The guides are the files in [art/](art/); [docs/drawing-art.md](../docs/drawing-art.md) says how it goes for the person asking |
| `add_drawing` | a whole drawing put in the design in one step, written as an SVG in millimetres: every shape an object sewn as it's drawn and as its `id` says, its middle at the hoop's or where it's asked for, one group by its name; one undo takes it back |
| `add_flower`, `update_flower` | a flower, as the app's Flower Generator makes one (since 0.3.16): a smart object, a group of its parts (a petal each, its center and the border round it, its stem, a leaf each), sewn after what's there, made from a `preset` or a `style` at `at` and set by any of the settings the app's Stitch panel has for it, each by the name the engine keeps it under, and refused, saying what it takes, where it's given otherwise; set otherwise by its group's id or any part's, only what's given changing, it's made again as one change, the parts there were keeping their ids; moved, turned or resized whole with `transform_objects`, it's made again there. The center's place, which its handle on the cloth sets in the app, is `center_offset`, a pair of shares `[across, down]` of the way to the head's edge, each from -0.5 to 0.5. `get_object` on its group or any of its parts says it's a flower and gives every setting in those names (`flower`, to give back whole or in part, a center off the middle with it), the preset and palette it's set as, its parts (`part`: `petal-3`, `center`…) and what's left out at its size; `get_design`'s groups say `"smart": "flower"`. The styles, presets and palettes there are, and what each setting takes, are in the tools' schemas and descriptions. Since 0.4.0 the styles `rose`, `peony` and `tulip`, the presets after `sunflower` (`botanical_cosmos`, `soft_poppy`, `garden_rose`, `minimalist_tulip`) and the settings of the Flower Generator's second phase are theirs too: how the petals stand (`arrangement`: `radial`, `spiral`, `cup`), `rings`, `ring_reach`, `ring_stagger` and `inner_thread`, `curvature`, `wave`, `scallop`, `fibres`, `fibre_length`, `fibre_thread`, `center_style`, `center_count` (0 as many as suit it), `spiral_turns`, `detail_thread`, `stem_angle`, `leaf_arrangement`, `leaf_angle`, `leaf_from`, `leaf_spread`, `veins`, `vein_count`, `vein_thread` and the `texture` mode; and the petals set by themselves, `petal_overrides`, a list of petals each `{"petal": 3}` with its `ring` (1 where it isn't given) and any of `length` and `width` (shares of what the flower gives it, 0.3 to 1.6 and 0.3 to 2.5), `turn` (−45 to 45°), `profile` and `thread`, given whole (an empty list makes every petal alike again) and given back whole by `get_object`; the parts of inner rings, fibers, a center's detail and a leaf's veins are `inner-petal-3`, `innermost-petal-3`, `fibres`, `detail` and `vein-2` |
| `add_eye`, `update_eye` | an eye, or a pair of eyes, as the app's Eye Generator makes one and its Stitch panel sets it (since 0.4.0): a smart object, a group of its parts (its white, iris, a shaded iris's bands, the line round its rim, its fibers, pupil, highlights, line, lashes, crease…), sewn after what's there, made from a `preset` or a `style` at `at` and set by any of the settings the panel has for it, each by the name the engine keeps it under and checked against the engine's own range for it (a width from 1 to 400 mm, lashes a whole number from 0 to 30), refused, saying the setting and what it takes, where it's given otherwise; given alone, `width` or `height` keeps its proportions; where it looks is `look`, a pair of shares `[across, down]` each from -1 to 1. Its pupil's shape (`pupil_shape`: `round`, `oval`, `slit`, `horizontal_slit`, `rounded_rectangle`), its iris's pattern (`iris_pattern`: `solid`, `radial`, `natural_fibres`, `spiral`, `two_tone`, `irregular_fibres`, with `texture_amount`, `texture_variation`, `fibre_spacing`, `fibre_length` and `spiral_turn`), `inner_ring`, `limbus_width`, an `expression` (`neutral`, `happy`, `sad`, `angry`, `surprised`, `sleepy`, `curious`, `friendly`) and its `expression_intensity` (0 to 1), an `eyebrow` (true or false, or an object of any of its `on`, `shape`, `thickness`, `rise`, `stitch` and `thread`, the rest kept as they are; a refusal names the one, `eyebrow.thickness`) and `lid_shading` with `lid_shade_thread` are set the same way; `pupil_round`, `pupil_slit` or `fibers` given alone set the shape or the pattern as they say, and get_object says `pupil_shape` and `iris_pattern` always. With `pair` it's a pair: one smart object of two eyes, the left the right turned over (`mirror`), picked, moved, turned, resized and set as one, sewn a part of both at a time; its own settings are `separation` (1 to 150 mm, inner corner to inner corner), `pair_turn`, `mirror`, `linked`, `shared_gaze` and `shared_light`; its `at` is its middle, `flip` and `flop` turn it over whole and `turn` leans each eye; its eyes' settings set both while it's `linked`, and, set apart, the one `side` says (`left` or `right`). `pair` on an eye makes it a pair, about where it is and as far apart as it's wide; off on a pair, it's its right eye again. Set otherwise by its group's id or any part's, only what's given changing, it's made again as one change, the parts there were keeping their ids; moved, turned or resized whole with `transform_objects`, it's made again there. `get_object` on its group or any of its parts says it's an eye and gives every setting in those names (`eye`, to give back whole or in part, with `pair` and a pair's own; of a pair set apart, its left eye's as `left_eye`, given back with `side: "left"`), the preset it's set as, its parts (`part`: `iris-2`, `pupil`…; a pair's by its side, `left/iris`) and what's left out at its size; `get_design`'s groups say `"smart": "eye"`. A preset of the person's own, kept in the app's settings, isn't offered. The styles and presets there are, each with its size, and what each setting takes, are in the tools' schemas and descriptions |
| `unlink_eye_pair` | a pair of eyes made two eyes of their own, as the app's Unlink Pair does (since 0.4.0): each set as it was in the pair and where it was, its parts the same objects; the left in the pair's group with its name, the right in a new one named as a new eye is; its answer is both, `eyes`, each as `add_eye` answers |
| `convert_to_paths` | a smart object (a flower, an eye or a pair of eyes) made an ordinary group, its parts as they are, as Convert to Editable Paths does (since 0.3.16) |
| `find_thread` | the nearest spool to a color in each maker's chart |
| `list_fonts`, `list_shapes` | the fonts and ready shapes there are, and, in the app, the shapes downloaded there |
| `undo`, `redo` | takes back the last change made here, and makes it again |
| `teach` | in the app, shows the person how something is done, in the app's own window (Teaching Mode, since 0.4.0): a lesson of `steps`, each a sentence (`say`) and what a hand does while it's read (`do`: a `tool` taken, a `menu` command chosen, a `panel` brought into view, a `click`, a `drag`, text to `type`, a `key`, a place to `point` at, the view to `zoom`, a `thread` chosen by its color, its name or its number in the chart the person uses, the nearest to a color where one is given, with no thread looked up first, any with a `tip` shown beside it), played on the window's real controls by a pointer of the teacher's own while a bar over the cloth lets the person pause, go a step at a time, go back and end it; what it does is done to the design, the person's to undo; at most 40 steps a call, 30 actions a step and 50 steps a lesson, given in parts with `more` (the first two or three steps at once, answered at once with what they leave, so the person is shown something while the rest is written); the call is answered when the lesson is over, or after 45 seconds with the lesson still playing (what was shown, the step that couldn't be shown and why, or that the person ended it); a lesson of the Agent panel's teacher that outlasts its call is shown to the teacher once it's over or has stopped, in a short turn of its own with what the design holds and its picture, to say whether it's what was asked or put it right with `from`, twice at most for one message and not once the person has written, ended it or taken it over; a step is stopped too where what it did didn't take (nothing drawn, another object picked, a field that took nothing); an object that an answer lists as "laid over" another covers much of the same cloth and sews on top of it (not said of a small detail on a larger part); it never reaches outside the design (no file opened, saved, exported, printed or sent, but File › Import… with the `file` to add); `from` changes the lesson that's open, its steps from that one on replaced by the `steps` given (from a step still to come only what's to come changes; from the one being shown or before it the design is put back as it was before that step and the lesson plays from there; refused while a video of the lesson is being made); a lesson is tried out of sight first, on a copy of the design in a copy of the app with no window (since 0.4.0): a step that can't be carried out is answered as an error with which and why before any of it is shown, for a control that isn't there with the nearest names that are and few of the others (nothing shown where it's the first; the steps before it shown, and only the rest to give again, where it's a later one), the steps of a later part tried behind the ones being shown, and an answer comes with a picture of the design (a PNG, 512 pixels on its longer side) and its objects by name, stitch, thread and place where the lesson drew, moved, resized, renamed or took something away; `draft`, for rare use as every lesson is tried in any case, tries the whole lesson out of sight and shows nothing, answered with whether every step can be carried out and the picture of what it would leave, and `show_draft`, by itself, shows the lesson drafted last as it was drafted; `practice`, on a lesson's first call or its draft, opens it in Split (since 0.4.0): the steps are carried out on a copy of the design at the left of the cloth, beside the person's own design at the right, which the lesson leaves as it was and is theirs to try each step on; the person can put Split on or off from the lesson's bar in any lesson, and the answer says where a lesson was shown on a copy; `reference_drawing` (`id`, `captions`, `from_part`; since 0.4.0) shows a lesson that draws a picture read with `reference_shapes` (two calls to its first step: the picture read once, then this with the first two or three captions): the plan's clicks are the app's own, each part's thread chosen in one `thread` action, and the agent gives its captions, one for laying the picture and one a part, a few a call, each call answered at once with how many are left and the next going on in the same lesson (none, or more than are left, is refused); the whole drawing is tried out of sight on the first call; each part is looked at once it's drawn, and where it isn't the outline that was planned the lesson stops there, the step taken back and the part named, to go on with `from_part` after reading the picture again; steps of the agent's own may follow the last captions (a part's mark on one, which is the app's own to put, is taken off), and a lesson of its own steps lays a picture with a click on the Layers panel's Add › Reference Image… given `file`, the path of a picture `reference_shapes` has read; a lesson that's been shown is saved as a video by the person, from its bar (made by the app, out of sight, with nothing asked of the agent), and `video_title` is what that video opens on where it should be another thing than the lesson's `title` (a string; left out, the `title`); a step that puts an earlier one right may say so with `fixes` (`step`, the earlier step's number; `do`, what's done there in its place, 1 to 30 actions; `say`, its sentence, where given): the lesson is shown in the window as it was given, and in a video the earlier step is done as `fixes` says and the step that has it is left out, as steps that only say or only point are |
| `reference_shapes` | in the app, reads a picture into the parts someone would draw over it, for a lesson that draws it (since 0.4.0), and changes nothing: `path`, the whole path of a picture's file on this computer (PNG, JPEG, BMP or GIF, at most 32 MB, in the person's home folder or a temporary one: not in a hidden folder, nor in Library or AppData there, nor anywhere else, and never an address; read only as a picture, never written, never run), or `reference`, the id of a reference picture laid on the design; `colors` (2 to 10; the picture's own where it isn't said) and `most` (the largest parts kept: 24, within 1 to 40). Answers `picture_mm`, `where` it lies or will (as Reference Image… lays it), `shapes` from the back to the front (each with `n`, `draw`: rectangle, ellipse, path or line, its `color`, the nearest `thread` of the chart in use, `box_mm`, `area_mm2` and, for a path or a line, `points_mm` with its `corner_points`; `copy_of` and `flip` for a part that's another over again, `on` for the part it lies on), `left_out`, `how` to draw from the list by hand, and `reference_drawing`, the plan `teach` shows: its `id`, the `parts` in the order they're drawn with each one's tool and thread, `captions_needed`, `steps`, and what isn't drawn (`same_thread`, `too_small_to_fit`). The last plan read is the one held, for the design it was read for. For the Agent panel's teacher the picture is shown on the cloth at once, faintly, where it will be laid |
| `ask_teach_or_do` | in the app, and only for the agent that works in the app's own Agent panel (since 0.4.0): puts a card in the conversation asking whether the person would rather be shown how (`task`, in a few words) or have it done, Teach me or Do it; answered `asked` true (end the reply: their choice is the next message) or false with why (Teaching Mode is on, they asked to be taught, they've just chosen, a card is open already) |
| `gui_guide` | in the app, what the window has, for writing a lesson or telling the person where something is (since 0.4.0): with no `topic`, in one answer to read once, how it's laid out, its tools, its panels, how a step names a place and how the usual things are done by hand; and two topics for what's rarely needed, every menu's command with its keys (`menus`) and what's on the screen now with how an open lesson stands (`screen`: the tools' bar, the bar under the cloth with where each of its controls stands, a slider with what it goes from and to, each panel's rows, what's open over the rest) |

The kinds of stitch: run, satin, blanket, border, couching and manual along an
outline; fill, contour, ripple, meander, flow, cross, motif, sashiko, tartan and
appliqué over what it encloses. Couching holds a yarn down with small
triangles, for a couching foot: along the outline, or with `fill` in
rows over what a closed one encloses, round and round or back and forth
(`rows`), from where `center` or `corner` say, ending where `back`
says; a zigzag's rows are aimed as a fill's (`angle`, `guide`,
`aim_fill`), and `check_design` says where a part is too small for any
yarn (`no_room_for_yarn`). A motif is one of the engine's patterns
by its name (`named`), and a fill has one worked into its rows as its
`texture`. A tartan's `sett` is its stripes, or a ready-made sett by its
name (gingham, buffalo_check, windowpane, tattersall, pinstripe,
awning_stripe) in the object's thread, and `one_way` lays its stripes
one way only, as bands. Each tool says its arguments in full when an agent lists them.

## In a program of its own

The crate is a library too (`broidy_mcp`), for a program that has designs
of its own and no files to keep them in. It gives the server a `Host`: the
designs there are, one read, one written back, a new one, the last change
taken back. `Session::hosted` makes the session, and `protocol::reply`
answers one message with one, over whatever carries them. Broidy's apps
are such programs: in the desktop app, the plug at the end of the tools'
bar turns the server on, and it answers at an address on the computer
(`http://127.0.0.1:7265/mcp/` and a code), each message a POST.

The desktop app can ask an agent itself, from its Agent panel: `ask` is
how each of the three it offers (Codex, Claude Code, Antigravity) is
started for one message with this server and nothing else of the computer
(`ask::run`), how what it prints as it works is read (`ask::Reader`: what
it says, each tool it uses, how it ends), what the app tells it of itself
first (`ask::BRIEF`), and how its maker installs it and says whether it's
signed in.

`list_designs` then says which designs there are, `new_design` starts one
by its name, and every other tool takes a design's id (or its name) as
`design`. A design is read from the program again after each change, so
an answer says what the program really holds.

Which tools are offered goes by what the program's designs hold, which it
says with `Host::holds`:

| `Holds` | the program | the tools it adds |
|---------|-------------|-------------------|
| (none) | keeps only what it has a place for: objects with their outlines, stitches and threads, in a hoop | the forty-six that need nothing more: drawing, lettering, changing, moving, the sewing order, checking, previewing, where the thread is heavy, threads, fonts, shapes, undo; and every tool that makes objects of objects or reads them: shapes combined, cut and built, borders, outlines, corners, words made shapes and adjusted, the whole design made simpler, fitted and repeated, fills aimed and motifs, the eraser, the scissors, what the thread does after an object, needle points read, and measuring |
| `whole` | keeps a design as the engine has it | the whole of `set_design`, `new_swatch`, `list_machines`, `redo` (`Host::redo`), `set_stitches` (needle points kept as they're set), and the pictures laid to draw over (`remove_reference`, `trace_reference`) |
| `files` | is on a computer whose files an agent can name | `export`, `add_photo`, `add_reference` (with `whole`), and `open_design` and `save_design` (`Host::open`, `Host::save`) in place of `import_design` (the desktop app's `open_design` opens an EXP in the threads of the `.inf` beside it, looked for where `io::thread_lists_beside` says, as `import_design` does) |
| `arranged` | shows layers and groups | the tools for layers and groups, and `group` and `layer` wherever objects are named; and, with `whole`, the flower's (`add_flower`, `update_flower`, `convert_to_paths`, since 0.3.16) and the eye's (`add_eye`, `update_eye`, `unlink_eye_pair`, since 0.4.0): a flower, an eye or a pair of eyes is a group that keeps what it's made from |
| `picks` | has objects picked on its screen | `get_selection` and `select_objects` (`Host::picked`, `Host::pick`) |
| `window` | has a window a lesson can be shown in | `teach`, `gui_guide`, `reference_shapes` and `ask_teach_or_do` (`Host::teach`, `Host::guide`, `Host::drawing`, `Host::offer`; since 0.4.0), and, while a lesson has the window (`Host::lesson`), every other tool told so: one that only looks is answered with a note of it, one that changes a design isn't run |

A program that says nothing holds the least: the iPad app does, and is
offered those forty-six. The desktop app holds the whole of a
design, files and what's picked, and shows how a design is arranged
(its groups, and its layers as the folders of its Layers panel), and
has a window to show a lesson in: it's
offered 78 of the 80 there are (72 before 0.4.0). The server that
stands alone keeps designs as files and has no window: it's offered 71,
`teach`, `gui_guide`, `reference_shapes` and `ask_teach_or_do` not
among them, and a call of one by name is told there's no window there,
and to say the steps in words.

Who's calling the desktop app's server decides which 78, or fewer
(`Role`, since 0.4.0). Its Agent panel runs two agents behind one
chat and marks the address it gives each: `?panel=1&role=work` for the
agent that works, which has every tool but `teach`, with
`ask_teach_or_do`; `?panel=1&role=teacher` for the teacher, which has
the sixteen of `TEACHERS` (the tools that read a design, `gui_guide`,
`reference_shapes` and `teach`) and so changes a design only by showing
a lesson. A role
is honoured only with the panel's mark. Any other caller is an agent
from outside: every tool but `ask_teach_or_do`, `teach` among them,
and `teaching_mode` in what `get_design` answers while the person has
Teaching Mode on in the panel (`Host::teaching`). Each is listed its
own tools and refused the other's by name. `ask::run` starts the
panel's agents: `Ask::role` puts the mark on the address, gives Claude
Code the tools by name (`--allowedTools`) and Antigravity its
permissions for them, and `ask::teachers` chooses the teacher's model
and effort (as chosen in the panel; else Claude Code's `sonnet` at
`low`, the others their own default at `low`). `ask::TEACHER` is the
teacher's brief.
`broidy_mcp::offered_with` gives the tools as a
person is told of them, for a program to list.

Words are set in the fonts the program gives `Session::hosted`. Broidy's
own are built in for the server that stands alone, by the `own-fonts`
feature: a program that brings its fonts can leave it out
(`default-features = false`).

## Having an agent connect

`broidy_mcp::connect` says what each of Claude Code, Codex and Antigravity
is told for it to find the server: a command to run once, or an entry in a
file of its settings. Either for a server at an address (the one inside an
app) or for one the agent starts (`broidy-mcp` itself). A program that
shows a person how to connect an agent asks it, and has no agent's ways to
keep up with itself.

## The protocol

The server speaks both forms of the protocol: the revisions that open with
an `initialize` handshake (2024-11-05 to 2025-11-25), and 2026-07-28, where
every request says its version and there's no handshake (`server/discover`
says what the server speaks). It offers tools only.
