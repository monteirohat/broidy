//! The tools that are about the app's window, where there is one: a
//! lesson shown in it, a step at a time, what the window has to name
//! in one, and a picture read for a lesson that draws it.

use super::{At, Tool};
use crate::session::Session;
use serde_json::json;

const TEACH: &str = "Shows the person how something is done in Broidy, in Broidy's own window: a lesson of steps, each one short sentence and what a hand does while it's read. A pointer of the teacher's own takes the tools, opens the menus, presses the controls and draws on the cloth, as the person would, at a pace to follow; a bar over the cloth has the step's sentence, and lets them pause, go a step at a time, go back, and end it. What a lesson does to the design is done to it: each step is a change of theirs to take back. With `practice` it's shown on a copy beside the design instead, which is left as it was.

The person waits until the first step is on the screen, so get there in few calls. What the window has, and how each thing is done by hand, is one answer of gui_guide's: read it with no topic, once, unless you've been told it already; get_design has the objects' names, where you weren't told them. gui_guide's `screen` topic, for what's on the screen now by the names a step uses, is needed only for a control whose exact name you can't know otherwise. A control is named as the window names it, never described. Don't read `screen` to watch a lesson play or to wait for one: each answer of this tool says what's needed to go on.

`steps`: [{\"say\": the sentence, \"do\": [actions]}]. A step with no `do` is words alone. An action is one of:
- {\"tool\": \"Fill\"}: takes a tool from the tools' bar, by its name.
- {\"menu\": \"View › Zoom to Fit\"}: chooses a command from the menus, by its path.
- {\"panel\": \"Stitch\"}: brings a panel into view and points at it.
- {\"click\": place}, with \"double\": true or \"right\": true where it's one of those.
- {\"drag\": {\"from\": place, \"to\": place, \"via\": [places]}}: pressed at one place, taken through the others, let go at the last. A shape is drawn out with one; a line drawn freehand goes through its `via`.
- {\"type\": \"12\"}: typed into the field just clicked, in place of what it held, and entered (\"enter\": false leaves it unentered).
- {\"key\": \"Escape\"}: a key, or a command's keys (\"Cmd+Z\"; Cmd is Ctrl on Windows and Linux).
- {\"point\": place}: the pointer rests there and nothing is pressed: to explain something without changing it.
- {\"zoom\": {\"object\": name}} or {\"zoom\": {\"mm\": [x, y], \"across_mm\": 10}}: the view drawn in on an object, or on a spot.
- {\"thread\": \"#1f7a2e\"}: chooses a thread, the nearest to that color in the chart the person uses; or one by its name or its number there ({\"thread\": \"Red\"}, {\"thread\": \"1624\"}). The pointer opens the threads, finds the thread, searching or scrolling where it's out of sight, and clicks it: no thread is looked up first, and no other action is needed. It's the thread of what's drawn next, and of whatever is picked.
Any of them takes \"tip\": a note shown beside what it uses; and a click, a drag or a key takes \"shift\", \"alt\", \"cmd\": true, held for it.

A place is: a control's name (\"Undo\"), or {\"label\": name, \"panel\": \"Stitch\", \"kind\": \"field\"} where the name alone isn't enough (kinds: button, field, slider, checkbox, menu item, tab, row, text); {\"object\": name or place in the design from 0, \"at\": [across, down]} for an object on the cloth, `at` from 0 to 1 over its bounds (its middle where it isn't said); {\"mm\": [x, y]} for a spot of the cloth, from the hoop's middle, x to the right and y down; {\"layer\": name} for an object's row in the Layers panel.

How things are done:
- A number is set by clicking its field (kind \"field\", by its row's name) and typing. A choice from a list: click the list, then click the choice.
- A slider is dragged: {\"drag\": {\"from\": {\"label\": \"Angle\", \"kind\": \"slider\"}, \"to\": {\"label\": \"Angle\", \"kind\": \"slider\", \"at\": [0.75, 0.5]}}}, `at` how far across the control itself, 0 to 1.
- A panel's settings are those of what's picked: pick the object first (the Select tool, then a click on it), one object alone where its stitch is set, and say so in the step.
- The teacher opens a panel that's closed, folded or put away by itself, scrolls to a control out of sight, and opens the tools behind a tool's button: no step is needed for those.
- A shape's thread is chosen before it's drawn: {\"thread\": its color}, the tool, the drag. What's just been drawn isn't picked; with something picked, press Escape before choosing the thread of the next shape, or what's picked takes that thread too.
- An object under others is clicked by its row in the Layers panel ({\"layer\": name}). A click on an object in a group takes the group.
- New objects are named as get_design names them (\"Fill 2\"), numbered on.
- Draw well: an exact shape with its own tool (Ellipse, Rectangle, Polygon, Star), one drag; any other outline point by point, with Curvature where any of it curves (a click at each point, a second click on it for a corner (the first point too, clicked twice before the next), a click on the first point to close; two corners with no point between them are joined straight; a point about every 30° to 45° the line turns, five for a half circle) and the Pen only where every side is straight, never for a round edge. The tools that draw by one drag of the hand (Running stitch, Satin stitch, Fill stitch, Brush, Blob Brush) are only for a lesson about drawing freehand, or where the person asks for one: never to trace a shape that has an exact outline. Parts go side by side, sharing the points of the edge between them, not a fill over a fill (it sews twice as dense), with no shape laid under parts that cover it, though a small detail may lie on a larger part; and an outline round a shape is made from the shape with the Border tool, a click on the object.
- Draw in close on small work (`zoom`) and choose View › Zoom to Fit after.
- What's under an open window or list can't be pressed: close it in a step first (its own button, or Escape).
- Keep to what was asked, in few steps and short sentences: one lesson where it can be one, and a first lesson short (a simple drawing is five or six steps).

A lesson never reaches outside the design: no step opens, saves, exports, prints or sends a file, starts a new design, copies or pastes, opens the settings, the extensions or the Agent panel. Only File › Import… may be chosen, with \"file\": the whole path of the file to add; and a picture to draw over is laid by the Layers panel's Add › Reference Image…, the click on that command given \"file\": the whole path of a picture reference_shapes has read ({\"click\": \"Reference Image…\", \"file\": path}, after a click on {\"label\": \"Add\", \"panel\": \"Layers\"}). For anything else of the kind, `point` at its control and say what it does.

At most 40 steps a call and 30 actions a step; a lesson holds 50 steps. A lesson of more than four steps is given in parts, so that the person isn't kept waiting for the whole of it: send the first two or three steps with `more`: true, before the rest is worked out. That call is answered at once, while they're shown, with what they leave in the design; write the next steps meanwhile and send only those, which join them, with `more` again while more are to come. Without `more` the call is answered when the lesson is over, or the person has taken it over: with what was shown; or with the step that couldn't be shown and why, to give again from that step on; or that they ended it, which is theirs to decide: then don't go on unless asked. `stop`: true, by itself, closes the open lesson.

A lesson is tried out of sight first, on a copy of the design, before the person is shown any of it: nothing is asked of you for it, and it takes a moment. A step that can't be carried out comes back as an error that says which step and why, as the window would say it; for a control that isn't there, with the nearest names that are and, the first time, some of what else is there. Where it was the first step, nothing was shown and the design is untouched: put it right and give the whole lesson again. Where steps before it could be carried out, the error says those are being shown: call again with only the steps from the failed one on, which join them. The steps of a later part are tried the same way, behind the ones being shown. An answer may come with a picture of the design as the steps leave it, and its objects by name, stitch, thread and place (x and y in whole mm): look at it, and where a step drew something other than was meant, put it right with `from`.

`draft`: true tries the whole lesson out of sight and shows nothing: the answer says that every step can be carried out, with a picture of what the lesson would leave, or which step can't be and why. Use it rarely: every lesson is tried out of sight before it's shown in any case, so a draft adds only the picture, and the person waits meanwhile. It's for a drawing whose parts have to meet exactly and can't be judged from their numbers, and once. Then {\"show_draft\": true}, by itself, shows the lesson as it was drafted, at once; or give the steps again, put right, without `draft`. A draft is the whole lesson in one call, without `more`; it's let go by any other call, and once the design, what's picked, the tool in hand or how the cloth is looked at has changed.

`practice`: true opens the lesson in Split, from its first step: the cloth in two, a copy of the design at the left, which the steps are carried out on, and the person's own design at the right, which the lesson leaves as it was and is theirs to try each step on, a step at a time. Use it where they ask to practise, for a demonstration that should change nothing, or where they want the design they have kept. It's for a lesson's first call, or its draft: the steps that follow with `more` go on on the copy, and it isn't given with `from`. The person may put Split on or off themselves from the lesson's bar, and take the teacher's work into their own design with Update: an answer says where a lesson was shown on a copy, and their design is then as they left it, not as the steps left the copy, so read it again before going on. The guide's `screen` topic says which side is in front.

`from`: changes the lesson that's open, where the person says it leaves something out or gets something wrong: the number of the first step to replace (one past the last adds to it), with the `steps` from there on. From a step still to come, only what's to come changes; from the step being shown or an earlier one, the design is put back as it was before that step and the lesson plays on from there. It stays the one lesson. Not later than a step that couldn't be shown.

`reference_drawing`: a lesson that draws a picture, over the picture, as someone who digitizes would: {\"id\": the plan's id from reference_shapes, \"captions\": [one short sentence each]}. Two calls to its first step: reference_shapes reads the picture, once, and its answer has the plan, every click of which is Broidy's own; then this, at once, with the first two or three of its `captions`, before the rest are written. You give only what the person reads: the first caption is for the step that lays the picture on the cloth (where it isn't laid already), and each one after it for a part, in the plan's order. The call is answered at once, saying how many are left and which parts they're for; the next call's captions, three or four a call, go on from there in the same lesson, with no `more` to give. Fewer captions than are left is the usual thing; more than are left, or none, is refused. A part of many points is drawn over more than one step: the earlier ones have captions of Broidy's own, and yours goes on the last. The whole drawing is tried out of sight on the first call, whatever part of it that call shows, so it isn't drafted or read a second time first: a part that can't be drawn is said then, with nothing shown. `steps` of your own may follow in the call that gives the last captions (a word to end on, or how one part is sewn). Each part is looked at once it's drawn: where it isn't the outline that was planned, the lesson stops there with the step taken back and the answer names the part: read the picture again (reference_shapes with `reference`, the picture being laid by then) and go on with `from_part`: that part's number. `title` and `practice` go with the first call as ever; `draft` only with every caption in one call; `from`, `show_draft` and `stop` aren't given with it.

A lesson that's been shown can be saved as a video by the person, from its bar (Video…): it's made by Broidy, out of sight, from the lesson's first step, and nothing is asked of you for it. `video_title`: what the video opens on, where that should be another thing than the lesson's `title` (a few words that say what's shown, for someone who hasn't seen the lesson); left out, it opens on the `title`. `fixes`, on a step that puts right what an earlier step got wrong (a part drawn in the wrong place and moved, a setting typed and typed again): {\"step\": that earlier step's number, \"do\": what it should have done, as a step's `do`, \"say\": its sentence where the old one no longer fits}. In the window the lesson is shown as you gave it; the step with `fixes` is left out of the video, where the earlier step is done as `fixes` says from the start. Steps that only say something or only point are left out of the video too.";

const GUIDE: &str = "What Broidy's window has, for writing a lesson (teach) or telling the person where something is. With no `topic` it's one answer, to be read once: how the window is laid out, every tool of the tools' bar with its key and the button it's behind, the panels and what each sets, how a step names a control, an object or a spot, and how the usual things are done by hand, as steps. Two topics have the rest, for the rare lesson that needs them. `menus`: every menu and command with its keys, and whether a lesson may choose it. `screen`: what's on the screen now, by the names a step uses (the tool in hand, the panels showing and each control in them, what's picked, any window or list that's open), which side is in front where a lesson is in Split, and how the open lesson stands: for a control's exact name where it can't be known otherwise, not to watch a lesson play. Names are in the language the window speaks.";

const SHAPES: &str = "Reads a picture into the parts someone would draw over it, for a lesson that draws it (teach with `reference_drawing`). Nothing is changed: no picture is laid and nothing is drawn. Use it where the person asks to be shown how a picture is drawn or digitized by hand, and for a picture's real places and colors before writing steps of your own over it. One reading is enough: give teach its plan at once, and read again only where teach says a part can't be drawn or didn't come out as planned.

Which picture: `path`, the whole path of a picture's file on this computer, as the person gave it; or `reference`, the id of a reference picture that's laid on the design already (get_design lists them, and so does the note of the design the Agent panel's teacher is given). A file is read only as a picture (PNG, JPEG, BMP or GIF, told by its name and by what it holds), of at most 32 MB, from the person's home folder (Pictures, Documents, Downloads, the Desktop and the like) or a temporary folder: not from a hidden folder, an app's own folders or the system's, and never from an address. It's never written and never run, and a path that can't be read says why. Where there's no picture, ask the person for one.

The picture is taken where the Layers panel's Add › Reference Image… lays it (as large as goes in the hoop with room to spare, its middle at the hoop's), or where it lies. Its regions of one color are found by Broidy's own tracing, as Trace finds them, each taken by its outer edge, from the back to the front; the ground is left out, and the largest `most` are kept (24 where it isn't said, 40 at most), none under 1 mm². `colors`, from 2 to 10, says how many colors to look for; left out, the picture's own are found. Flat pictures of a few solid colors and clean edges read best; a photograph reads as many small parts.

The answer: `picture_mm`; `where` the picture lies or will; `shapes`, each part with its number `n`, how it's drawn (`draw`: rectangle, ellipse, path or line), its color and the nearest thread of the chart in use, its box, its area and, for a path or a line, the points a hand would click and which of them are corners (a part that is another over again says so: `copy_of`, `flip`; and `on` is the part it lies on); `left_out`, how many smaller parts weren't kept; `how` to draw from the list by hand; and `reference_drawing`, the plan: its `id` to give teach, the parts in the order they're drawn with each one's tool and thread, `captions_needed` (one for laying the picture where it isn't laid, and one a part) and what isn't drawn (`same_thread`: a part lying on one of its own thread; `too_small_to_fit`: the smallest, where there are more than a lesson holds). The plan is kept for the design it was read for, the last one read only. For the Agent panel's teacher the picture is shown on the cloth at once, faintly, where it will be laid, until the lesson lays it or the turn ends without one.";

const ASK: &str = "Asks the person, with a card in the conversation, whether they'd like to be shown how to do this themselves or to have it done: two buttons, Teach me and Do it. Call it before doing or showing anything when there's a fair chance they want to learn: they ask how something is done, why something is as it is, or how they'd put it right by hand. Not for a plain request for a result, not when they've asked to be taught (that message has gone to the teacher already), not for a question that words alone answer, and not twice for one request. `task`: what they asked for, in a few words, shown on the card. Answered `asked`: true: end your reply now, in a line at most; their choice is their next message. Answered `asked`: false with why: no card was shown, so go on as the reason says.";

pub(super) fn tools() -> Vec<Tool> {
    let place = "A place: a control's name; {\"label\", \"panel\", \"kind\", \"at\"}; {\"object\", \"at\"}; {\"mm\": [x, y]}; {\"layer\": name}.";
    vec![
        Tool {
            name: "teach",
            title: "Show a lesson",
            description: TEACH.into(),
            arguments: json!({
                "steps": {
                    "type": "array",
                    "description": "The steps, in order: at most 40 a call.",
                    "items": {
                        "type": "object",
                        "properties": {
                            "say": {"type": "string", "description": "One short sentence: what this step does, as the person reads it."},
                            "do": {
                                "type": "array",
                                "description": format!("What a hand does, in order: at most 30. Each has one of tool, menu, panel, click, drag, type, key, point, zoom, thread. {place}"),
                                "items": {"type": "object"},
                            },
                            "fixes": {
                                "type": "object",
                                "description": "Only on a step that puts right what an earlier step got wrong: how that step is shown in a video of the lesson, which leaves this one out.",
                                "properties": {
                                    "step": {"type": "integer", "minimum": 1, "description": "The number of the earlier step."},
                                    "do": {"type": "array", "description": "What's done in that step in the video, in its place: 1 to 30 actions, as a step's `do`.", "items": {"type": "object"}},
                                    "say": {"type": "string", "description": "Its sentence in the video, where the step's own no longer fits."},
                                },
                                "required": ["step", "do"],
                            },
                        },
                        "required": ["say"],
                    },
                },
                "title": {"type": "string", "description": "What the lesson is called."},
                "video_title": {"type": "string", "description": "What a video of the lesson opens on, where that's another thing than its `title`."},
                "more": {"type": "boolean", "description": "More steps follow in another call: this one is answered once its steps have been tried out of sight, while they're shown."},
                "draft": {"type": "boolean", "description": "Tries the whole lesson out of sight and shows nothing: answered with whether every step can be carried out, and a picture of what it would leave."},
                "show_draft": {"type": "boolean", "description": "Shows the lesson drafted last, as it was drafted. Given by itself."},
                "practice": {"type": "boolean", "description": "Opens the lesson in Split, from its first step: shown on a copy beside the person's own design, which is left as it was. On a lesson's first call, or its draft."},
                "from": {"type": "integer", "minimum": 1, "description": "Changes the open lesson: these `steps` take the place of its steps from this one on (one past its last adds to it)."},
                "reference_drawing": {
                    "type": "object",
                    "description": "A lesson that draws a picture read with reference_shapes: the plan's clicks are Broidy's, and these are its captions, a few a call.",
                    "properties": {
                        "id": {"type": "string", "description": "The plan's id, as reference_shapes answered it."},
                        "captions": {
                            "type": "array",
                            "description": "What the person reads, one short sentence each, in the plan's order from where the last call left off: three or four a call, never more than are left.",
                            "items": {"type": "string"},
                        },
                        "from_part": {"type": "integer", "minimum": 1, "description": "Goes on from this part, after one didn't come out as planned and the picture was read again."},
                    },
                    "required": ["id", "captions"],
                },
                "stop": {"type": "boolean", "description": "Closes the open lesson. Given by itself."},
            }),
            needed: &[],
            design: false,
            looks: false,
            removes: false,
            at: At::Window,
            run: Session::teach,
        },
        Tool {
            name: "reference_shapes",
            title: "Read a picture to draw",
            description: SHAPES.into(),
            arguments: json!({
                "path": {"type": "string", "description": "The whole path of a picture's file on this computer: PNG, JPEG, BMP or GIF, at most 32 MB, in the person's home folder or a temporary one."},
                "reference": {"type": "integer", "description": "Instead of `path`: the id of a reference picture laid on the design, as get_design lists them."},
                "colors": {"type": "integer", "minimum": 2, "maximum": 10, "description": "How many colors to look for. The picture's own where it isn't said."},
                "most": {"type": "integer", "minimum": 1, "maximum": 40, "description": "The most parts to keep, the largest: 24 where it isn't said."},
            }),
            needed: &[],
            design: false,
            looks: true,
            removes: false,
            at: At::Window,
            run: Session::reference_shapes,
        },
        Tool {
            name: "ask_teach_or_do",
            title: "Ask: teach me, or do it",
            description: ASK.into(),
            arguments: json!({
                "task": {"type": "string", "description": "What was asked, in a few words: the card's second line."},
            }),
            needed: &["task"],
            design: false,
            looks: true,
            removes: false,
            at: At::Window,
            run: Session::ask_teach_or_do,
        },
        Tool {
            name: "gui_guide",
            title: "Describe the window",
            description: GUIDE.into(),
            arguments: json!({
                "topic": {
                    "type": "string",
                    "enum": ["menus", "screen"],
                    "description": "Left out, the whole guide in one answer. `menus` and `screen` have what that answer leaves out.",
                },
            }),
            needed: &[],
            design: false,
            looks: true,
            removes: false,
            at: At::Window,
            run: Session::gui_guide,
        },
    ]
}
