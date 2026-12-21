//! The tools that are about the app's window, where there is one: a
//! lesson shown in it, a step at a time, and what the window has to
//! name in one.

use super::{At, Tool};
use crate::session::Session;
use serde_json::json;

const TEACH: &str = "Shows the person how something is done in Broidy, in Broidy's own window: a lesson of steps, each one short sentence and what a hand does while it's read. A pointer of the teacher's own takes the tools, opens the menus, presses the controls and draws on the cloth, as the person would, at a pace to follow; a bar over the cloth has the step's sentence, and lets them pause, go a step at a time, go back, and end it. What a lesson does to the design is done to it: each step is a change of theirs to take back. With `practice` it's shown on a copy beside the design instead, which is left as it was.

Before writing one, find out what's there: gui_guide for the tools, menus, panels and how each thing is done by hand, and its `screen` topic for what's on the screen now, by the names a step uses; get_design for the objects' names. A control is named as the screen names it, never described.

`steps`: [{\"say\": the sentence, \"do\": [actions]}]. A step with no `do` is words alone. An action is one of:
- {\"tool\": \"Fill\"}: takes a tool from the tools' bar, by its name.
- {\"menu\": \"View › Zoom to Fit\"}: chooses a command from the menus, by its path.
- {\"panel\": \"Stitch\"}: brings a panel into view and points at it.
- {\"click\": place}, with \"double\": true or \"right\": true where it's one of those.
- {\"drag\": {\"from\": place, \"to\": place, \"via\": [places]}}: pressed at one place, taken through the others, let go at the last. A shape is drawn out with one; a line drawn by hand goes through its `via`.
- {\"type\": \"12\"}: typed into the field just clicked, in place of what it held, and entered (\"enter\": false leaves it unentered).
- {\"key\": \"Escape\"}: a key, or a command's keys (\"Cmd+Z\"; Cmd is Ctrl on Windows and Linux).
- {\"point\": place}: the pointer rests there and nothing is pressed: to explain something without changing it.
- {\"zoom\": {\"object\": name}} or {\"zoom\": {\"mm\": [x, y], \"across_mm\": 10}}: the view drawn in on an object, or on a spot.
Any of them takes \"tip\": a note shown beside what it uses; and a click, a drag or a key takes \"shift\", \"alt\", \"cmd\": true, held for it.

A place is: a control's name (\"Undo\"), or {\"label\": name, \"panel\": \"Stitch\", \"kind\": \"field\"} where the name alone isn't enough (kinds: button, field, slider, checkbox, menu item, tab, row, text); {\"object\": name or place in the design from 0, \"at\": [across, down]} for an object on the cloth, `at` from 0 to 1 over its bounds (its middle where it isn't said); {\"mm\": [x, y]} for a spot of the cloth, from the hoop's middle, x to the right and y down; {\"layer\": name} for an object's row in the Layers panel.

How things are done:
- A number is set by clicking its field (kind \"field\", by its row's name) and typing. A choice from a list: click the list, then click the choice.
- A slider is dragged: {\"drag\": {\"from\": {\"label\": \"Angle\", \"kind\": \"slider\"}, \"to\": {\"label\": \"Angle\", \"kind\": \"slider\", \"at\": [0.75, 0.5]}}}, `at` how far across the control itself, 0 to 1.
- A panel's settings are those of what's picked: pick the object first (the Select tool, then a click on it), one object alone where its stitch is set, and say so in the step.
- The teacher opens a panel that's closed, folded or put away by itself, scrolls to a control out of sight, and opens the tools behind a tool's button: no step is needed for those.
- What's just been drawn stays picked: press Escape or click bare cloth before drawing the next shape beside it.
- An object under others is clicked by its row in the Layers panel ({\"layer\": name}). A click on an object in a group takes the group.
- New objects are named as get_design names them (\"Fill 2\"), numbered on.
- Draw in close on small work (`zoom`) and choose View › Zoom to Fit after.
- What's under an open window or list can't be pressed: close it in a step first (its own button, or Escape).
- Keep to what was asked, in few steps and short sentences: one lesson where it can be one.

A lesson never reaches outside the design: no step opens, saves, exports, prints or sends a file, starts a new design, copies or pastes, opens the settings, the extensions or the Agent panel. Only File › Import… may be chosen, with \"file\": the whole path of the file to add. For anything else of the kind, `point` at its control and say what it does.

At most 40 steps a call and 30 actions a step; a lesson holds 50 steps. A long lesson is given in parts: `more`: true says more steps follow, and the call is answered at once, while the first are shown; the next call's steps join them. Without `more` the call is answered when the lesson is over, or the person has taken it over: with what was shown; or with the step that couldn't be shown and why, to give again from that step on; or that they ended it, which is theirs to decide: then don't go on unless asked. `stop`: true, by itself, closes the open lesson.

A lesson is tried out of sight first, on a copy of the design, before the person is shown any of it: nothing is asked of you for it, and it takes a moment. A step that can't be carried out comes back as an error that says which step and why, as the window would say it, with what's there by name. Where it was the first step, nothing was shown and the design is untouched: put it right and give the whole lesson again. Where steps before it could be carried out, the error says those are being shown: call again with only the steps from the failed one on, which join them. The steps of a later part are tried the same way, behind the ones being shown. An answer may come with a picture of the design as the steps leave it, and its objects by name, stitch, thread and place (x and y in whole mm): look at it, and where a step drew something other than was meant, put it right with `from`.

`draft`: true tries the whole lesson out of sight and shows nothing: the answer says that every step can be carried out, with a picture of what the lesson would leave, or which step can't be and why. Use it where what gets drawn matters and you'd rather see it before the person does, not for every lesson. Then {\"show_draft\": true}, by itself, shows the lesson as it was drafted, at once; or draft it again, changed. A draft is the whole lesson in one call, without `more`; it's let go by any other call, and once the design, what's picked, the tool in hand or how the cloth is looked at has changed.

`practice`: true opens the lesson in Split, from its first step: the cloth in two, a copy of the design at the left, which the steps are carried out on, and the person's own design at the right, which the lesson leaves as it was and is theirs to try each step on, a step at a time. Use it where they ask to practise, for a demonstration that should change nothing, or where they want the design they have kept. It's for a lesson's first call, or its draft: the steps that follow with `more` go on on the copy, and it isn't given with `from`. The person may put Split on or off themselves from the lesson's bar, and take the teacher's work into their own design with Update: an answer says where a lesson was shown on a copy, and their design is then as they left it, not as the steps left the copy, so read it again before going on. The guide's `screen` topic says which side is in front.

`from`: changes the lesson that's open, where the person says it leaves something out or gets something wrong: the number of the first step to replace (one past the last adds to it), with the `steps` from there on. From a step still to come, only what's to come changes; from the step being shown or an earlier one, the design is put back as it was before that step and the lesson plays on from there. It stays the one lesson. Not later than a step that couldn't be shown.";

const GUIDE: &str = "What Broidy's window has, for writing a lesson (teach) or telling the person where something is. With no `topic`: how the window is laid out, and the topics. `tools`: every tool of the tools' bar, its key, what it's for and which button it's behind. `menus`: every menu and command with its keys, and whether a lesson may choose it. `panels`: the panels and what each sets. `places`: how a step names a control, an object or a spot. `by_hand`: how the usual things are done by hand, a step at a time. `screen`: what's on the screen now, by the names a step uses (the tool in hand, the panels showing and each control in them, what's picked, any window or list that's open), which side is in front where a lesson is in Split, and how the open lesson stands. Names are in the language the window speaks.";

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
                                "description": format!("What a hand does, in order: at most 30. Each has one of tool, menu, panel, click, drag, type, key, point, zoom. {place}"),
                                "items": {"type": "object"},
                            },
                        },
                        "required": ["say"],
                    },
                },
                "title": {"type": "string", "description": "What the lesson is called."},
                "more": {"type": "boolean", "description": "More steps follow in another call: this one is answered once its steps have been tried out of sight, while they're shown."},
                "draft": {"type": "boolean", "description": "Tries the whole lesson out of sight and shows nothing: answered with whether every step can be carried out, and a picture of what it would leave."},
                "show_draft": {"type": "boolean", "description": "Shows the lesson drafted last, as it was drafted. Given by itself."},
                "practice": {"type": "boolean", "description": "Opens the lesson in Split, from its first step: shown on a copy beside the person's own design, which is left as it was. On a lesson's first call, or its draft."},
                "from": {"type": "integer", "minimum": 1, "description": "Changes the open lesson: these `steps` take the place of its steps from this one on (one past its last adds to it)."},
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
                    "enum": ["tools", "menus", "panels", "places", "by_hand", "screen"],
                    "description": "What to be told of. The layout and the topics where it isn't said.",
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
