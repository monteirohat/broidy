# Extensions for Broidy

An extension is a program of your own that Broidy's desktop app runs on the
design in front of you. It appears in the **Extensions** menu; chosen there,
it can read the design and change it: add shapes and lettering, restyle
what's there, check it, export it. Anything one of Broidy's
[MCP tools](../mcp/README.md#tools) does, an extension can do.

It can be written in any language that can make an HTTP request: Python, a
shell script, JavaScript, Rust. Broidy starts it, tells it where to reach
the design, and waits for it to finish.

If you were given an extension and only want to use it, read the first
three sections. If you want to write one,
[Writing an extension for Broidy](writing-an-extension.md) builds one from
nothing, a step at a time; the rest of this page is what to look things up
in once you have.

## Installing one

**From Broidy's catalog.** Choose **Extensions › Get Extensions…**: the
Extensions window opens on the list of the ones there are to download, each
with what it does, whether it changes the design or only reads it, and who
made it. Press **Download** on the one you want. It's in the **Extensions**
menu at once; Broidy doesn't have to be restarted. When the catalog has a
newer version of one you have, its button says **Update**.

![The Extensions window, on the extensions to download](images/extensions.png)

The catalog is the [`extensions`](../extensions) folder of Broidy's
repository: what's in it was looked at before it was let in. It needs a
connection.

**From a file someone gave you.**

1. In Broidy, choose **Extensions › Add Extension…**
2. Choose the extension: the `.zip` file you downloaded, as it is, or, if
   you have it as a folder, the `extension.json` file inside that folder.
3. The **Extensions** window opens with it in the list, and it's in the
   **Extensions** menu.

Adding or updating an extension you already have replaces it. The one that
was there goes to the Trash.

## Seeing the ones you have

**Extensions › Manage Extensions…** opens the Extensions window on its
**Installed** list, with every extension that's installed:
its name and version, what it does, whether it changes the design or only
reads it, and who made it. From each row you can:

- **Run** it on the design that's open;
- open **its folder** (the folder button);
- **remove** it (the bin): Broidy asks first, and its folder goes to the
  Trash, so it can be got back.

An extension whose `extension.json` has something wrong with it is listed
too, with what's wrong.

Extensions are kept in a folder beside Broidy's settings, which
**Open Extensions Folder** shows. Putting an extension's folder there by
hand works just as well as Add Extension:

| System | Where |
|---|---|
| macOS | `~/Library/Application Support/Broidy/extensions` |
| Windows | `%APPDATA%\Broidy\extensions` |
| Linux | `~/.config/broidy/extensions` |

(The menu item is the sure way to it: it opens the folder wherever it is.)
The menu notices a folder put there within a second: no restart.

## Running one, and what to know before you do

Open a design, then choose the extension in the **Extensions** menu. If it
asks for anything (how many, what size, which color), a window asks you
first. Press **Run**.

![An extension asking what it asks before it runs](images/extension-asking.png)

**An extension is a program.** It runs on your computer and can do there
whatever you can: read your files, use the network. Broidy can't look inside
it. The first time you run one, and again whenever its files have changed,
its window shows the command it's about to run, in a line at its foot; point
at the line and Broidy says the rest. Run only extensions from people you
trust, as you would any other program.

What Broidy does guarantee is about the design:

- An extension reaches only the design you ran it on, never another that's
  open.
- One that says it only reads the design can't change it.
- Everything it changes is **one change**: a single **Undo** takes all of
  it back.
- If it fails, or you press **Cancel** while it runs, the design is exactly
  as it was.

## Writing one

[Writing an extension for Broidy](writing-an-extension.md) is where to
start: it builds a small one step by step, from an empty folder to a button
in Broidy's window. What follows is the whole of what an extension can say
and is told.

There's a finished example in this repository too,
[`extensions/scatter-stars`](../extensions/scatter-stars): get it with
**Extensions › Get Extensions…** and it's in the menu. It's about a hundred
lines of Python with nothing to install.

The catalog's other one,
[`extensions/embroidery-cost`](../extensions/embroidery-cost), only reads the
design, and keeps its window: asked the price of a spool of thread and the
metres in one, **Calculate** shows what the design costs to sew in thread,
in the language Broidy is speaking.

### The folder

```
scatter-stars/
  extension.json    what it is
  scatter.py        the program
  star.svg          the picture of its button
```

The folder's name is what Broidy knows the extension by. Folders whose names
begin with `.` or `_` are skipped.

### extension.json

```json
{
  "name": "Scatter Stars",
  "description": "Scatters stars over the hoop, each clear of the others.",
  "run": ["python3", "scatter.py"],
  "changes": true,
  "button": {"place": "bar", "icon": "star.svg"},
  "params": [
    {"id": "count", "label": "Stars", "kind": "number", "default": 12, "min": 1, "max": 60},
    {"id": "thread", "label": "Thread color", "kind": "text", "default": "#D4A017"},
    {"id": "stitch", "label": "Sewn as", "kind": "choice", "options": ["Fill", "Outline"]},
    {"id": "same", "label": "The same every time", "kind": "toggle"}
  ]
}
```

| Key | | What it is |
|---|---|---|
| `name` | needed | What it's called in the menu. Up to 80 characters. |
| `run` | needed | The program to run and its arguments, as a list. The first is looked for in the extension's own folder, then where a terminal would find it. |
| `description` | | A sentence or two on what it does, shown before it runs and in the Extensions window. |
| `version` | | Which version this is, as you write it: `"1.2"`. Shown after the name in the Extensions window. In the catalog, it's what tells Broidy there's an update: change it whenever you change the extension. |
| `author` | | Who made it. Shown in the Extensions window. |
| `changes` | | `true` if it changes the design. Left out, it can only read: every tool that would change the design is refused. |
| `params` | | What to ask the person before it runs: up to 24, each as below. |
| `button` | | A button of its own in Broidy's window, besides the menu item: see [A button in the window](#a-button-in-the-window). |
| `window` | | It keeps its window, and shows what it finds there: see [A window that stays](#a-window-that-stays). |

Each of the `params` has an `id` (a small letter, then small letters, digits
and `_`; it's how your program gets the value), a `label` (what the person
reads; the `id`, if you leave it out) and a `kind`:

| `kind` | Asked with | Other keys | Your program gets |
|---|---|---|---|
| `number` | a field | `default` (0), `min`, `max` | a number |
| `text` | a field | `default` | a string |
| `toggle` | a switch | `default` (`false`) | `true` or `false` |
| `choice` | a list | `options` (needed), `default` (the first) | the option chosen, a string |

A number outside `min` and `max` isn't accepted: your program never sees one.

### A button in the window

An extension is always in the **Extensions** menu. It can also have a button
that runs it, in one of two places:

```json
"button": {"place": "bar", "icon": "star.svg"}
```

| `place` | Where the button is |
|---|---|
| `bar` | In the bar over the design, after **Player**, past a line: its picture with the extension's name under it. |
| `tools` | In the tools' bar down the left, under the thread color, past a line: its picture alone, with the name when it's pointed at. |

`icon` is an SVG file in the extension's folder. Draw it as Broidy's own
icons are drawn and it will sit well among them: a 24 × 24 `viewBox`, lines 2
wide with round ends, nothing filled. Only its shape is used: Broidy paints
it in the bar's own color, light or dark, whatever colors the file has. Keep
it under 64 KB. Leave `icon` out and the button has the picture every
extension has.

Pressing the button is the same as choosing the extension in the menu.
A long name is cut short under a bar button, so a short one reads best. If
many extensions ask for buttons, Broidy shows as many as there's room for;
the menu always has them all.
Keys Broidy doesn't know are ignored. If the file can't be read, the
extension is in the menu greyed out, by its folder's name; hover over it (on
Windows and Linux) to see what's wrong.

An extension with a name ending in three dots in the menu asks something
first; one without runs straight away once it has been allowed.

### A window that stays

An extension that works something out, a price or a count, is better used
as a calculator is: set what it asks, press its button, read the answer,
change something, press again. Say so in `extension.json`:

```json
"window": {"button": "Calculate"}
```

Then the window that asks what it asks isn't put away when it's run. In
place of **Run** it has a button by the name you give (32 characters at
most; **Run**, if you give none), and **Close** in place of Cancel. What
your program prints on standard output is shown in the window, under what
it asks, and not in a notice; if it fails, why is shown there too.

![An extension that keeps its window, with what it found under what it asks](images/extension-window.png)

Each line printed is a row of the answer:

| Your program prints | The window shows |
|---|---|
| `Thread<TAB>5.70 m` | a row: what it is at the left, how much at the right |
| `Thread<TAB>5.70 m<TAB>$10.00 / 5,000 m` | the same, with the third under the first, smaller |
| `=Total<TAB>$0.01` | what it all comes to: larger, past a line |
| `Anything without a tab` | the line as it is |

Your program is told with `BROIDY_WINDOW=1` that what it prints is shown
this way. A Broidy from before 0.3.11 doesn't know `window`: it runs the
extension with Run, says what's printed in a notice, and doesn't set
`BROIDY_WINDOW`; print plain sentences there if you want it to read well
in both.

What the person sets in a window that stays is remembered from one launch
of Broidy to the next (since 0.3.16), each of your `params` by its `id` and
its `kind`. When you change the extension, keep the `id` and the `kind` of
what you still ask, and they'll find it as they left it; a param that's
new, or has another `id` or `kind`, starts at its `default`, and so does a
number now outside its `min` and `max`, or a choice whose option is gone.

### What your program is told

Broidy starts the program in the extension's own folder, with these in its
environment:

| Variable | What it holds |
|---|---|
| `BROIDY_MCP_URL` | Where Broidy's MCP server answers, for this run alone. |
| `BROIDY_DESIGN` | What the design goes by there: pass it as `design` to every tool. |
| `BROIDY_DESIGN_NAME` | The design's name, as its tab has it. |
| `BROIDY_DESIGN_FILE` | The design's file, if it has been saved. Not set otherwise. |
| `BROIDY_PARAMS` | What the person set, as a JSON object by `id`: `{"count": 12, "thread": "#D4A017", "stitch": "Fill", "same": false}`. |
| `BROIDY_PARAM_<ID>` | Each of those on its own, for a shell script: `BROIDY_PARAM_COUNT=12`. |
| `BROIDY_LANGUAGE` | The language Broidy is speaking: `de`, `en`, `es`, `fr`, `it`, `nl`, `pl`, `pt` or `tr`, and since 0.4.1 `ru`, `ja`, `zh-Hans` or `ko`. One you have no words for is best answered in English. |
| `BROIDY_VERSION` | Broidy's version. |
| `BROIDY_WINDOW` | `1` where what it prints is shown in the window it keeps ([A window that stays](#a-window-that-stays)). Not set otherwise. |

It's given nothing on its standard input.

### Working on the design

Send each tool call to `BROIDY_MCP_URL` as an HTTP `POST` with a JSON body,
as [MCP](https://modelcontextprotocol.io) has it:

```json
{"jsonrpc": "2.0", "id": 1, "method": "tools/call",
 "params": {"name": "add_shape", "arguments": {
   "design": "design-3",
   "shape": {"kind": "circle", "center": [0, 0], "radius": 10},
   "stitch": {"kind": "fill"},
   "thread": "#1d4ed8"}}}
```

The answer's `result.content[0].text` is what the tool says, usually JSON
itself; `result.isError` is `true` where it refused, and the text says why.
`{"jsonrpc": "2.0", "id": 1, "method": "tools/list"}` lists every tool with
its arguments, and [the server's page](../mcp/README.md#tools) describes
them. Lengths are millimetres, from the middle of the hoop, x to the right
and y down.

From a shell, with `curl`:

```sh
#!/bin/sh
curl -s -X POST -H 'Content-Type: application/json' "$BROIDY_MCP_URL" -d "{
  \"jsonrpc\": \"2.0\", \"id\": 1, \"method\": \"tools/call\",
  \"params\": {\"name\": \"add_shape\", \"arguments\": {
    \"design\": \"$BROIDY_DESIGN\",
    \"shape\": {\"kind\": \"circle\", \"center\": [0, 0], \"radius\": $BROIDY_PARAM_RADIUS},
    \"stitch\": {\"kind\": \"fill\"}, \"thread\": \"#1d4ed8\"}}}" > /dev/null
echo "A circle added."
```

A few things are different from what an agent connected to the same server
gets:

- **One design.** `list_designs` lists the one you were run on, and every
  tool refuses any other. `new_design`, `open_design` and `save_design` are
  refused: an extension doesn't open or save, the person does. (`export`
  works: writing a machine file somewhere isn't saving the design.)
- **No undo.** `undo` and `redo` are refused. If something goes wrong, exit
  with a status other than 0: Broidy puts the design back as it was.
- **Read only, unless you said otherwise.** Without `"changes": true`, every
  tool that would change the design is refused.
- **The address is yours alone, and only for the run.** Once your program
  has ended, nothing answers there.

### Talking to the person

| Your program | Broidy |
|---|---|
| prints a line on standard error | shows it under "Running…" while it runs (the last line) |
| prints on standard output, then exits with 0 | says it in a notice once it's done, a line each (the last twelve) |
| prints nothing on standard output, exits with 0 | says nothing: the change on the cloth speaks for itself |
| exits with another status | puts the design back as it was, and says what was printed on standard error as the reason |

So: progress goes to standard error, the result to standard output, and a
failure is a message on standard error and a status other than 0. In Python,
`sys.exit("There's no room left in the hoop.")` does both.

Print progress as you go (in Python, `print(..., file=sys.stderr,
flush=True)`): each tool call that changes the design also shows on the cloth
as it's made.

### Giving it to someone

Zip the extension's folder and send the `.zip`: whoever gets it adds it with
**Extensions › Add Extension…**, without unzipping. A `.zip` holds one
extension, at its top or inside a folder (so the archive a code host makes
of a repository works, if the repository is one extension). A script that
begins with `#!` is made runnable when it's unpacked, whatever the archive
says.

### Putting it in the catalog

To have your extension in **Get Extensions** for everyone, add its folder to
the [`extensions`](../extensions) folder of Broidy's repository with a pull
request: [extensions/README.md](../extensions/README.md) says how, and what
one of the catalog has to say of itself.

### Things to keep in mind

- **Make it executable**, if `run` names a script directly
  (`"run": ["./stars.sh"]`): `chmod +x stars.sh`. Naming the interpreter
  (`"run": ["python3", "stars.py"]`) needs no such thing, and is what works
  on Windows too (where Python is often `python` or `py`).
- **Don't go through a proxy.** The server is on the same computer. Some
  HTTP libraries send every request through the system's proxy unless told
  not to; the example shows how to tell Python's.
- **One at a time.** Broidy runs one extension at a time, and the person
  waits for it, with Cancel in front of them. Cancel stops your program and
  everything it started.
- **The person's language.** `BROIDY_LANGUAGE` is there for what you print.
  The names in `extension.json` are in one language.
- **When your files change, Broidy asks again.** Whoever runs the extension
  is shown the command once more the next time: that's meant.

## What isn't there yet

- No extensions on the iPad: there, apps can't run other programs.
- The names in `extension.json`, and so in the catalog, are in one
  language.
- An extension is an item in the Extensions menu, a row in the Extensions
  window and, if it asks, a button in a bar. It can't add a panel or a tool
  of its own to the window: it's asked a few things and runs, once or, where
  it keeps its window, as often as its button is pressed.
