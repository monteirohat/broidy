# Writing an extension for Broidy

An extension is a small program of your own that Broidy's desktop app runs
on the design that's open. This page builds one from nothing, a step at a
time: **Frame**, which sews a frame round whatever is in the design. By the
end it asks the person what they want, says what it did, fails politely,
has a button of its own in Broidy's window, and is ready to give to someone
else.

It takes about a quarter of an hour. You need Broidy's desktop app, a text
editor, and [Python 3](https://www.python.org/downloads/), only because
this page's example is written in it. An extension can be written in
anything that can make an HTTP request: a shell script with `curl`,
JavaScript, Rust.

[Extensions for Broidy](extensions.md) is the page for whoever uses
extensions, and has the full list of what an `extension.json` can say. This
page is the way in.

![An extension asking what it asks, with its button in the bar behind it](images/extension-asking.png)

## How it works, in a minute

Broidy has a server inside it that speaks
[MCP](https://modelcontextprotocol.io), the way AI assistants talk to
programs. It offers some sixty **tools**: `add_shape`, `add_text`,
`get_design`, `update_object`, `export`, and so on.
[The server's page](../mcp/README.md#tools) lists them all.

When someone chooses your extension in the **Extensions** menu, Broidy:

1. asks them whatever your extension wants to know;
2. starts your program, and tells it, in its environment, the address
   where the server answers and which design it was run on;
3. waits while your program calls tools at that address;
4. when your program ends, says what it printed, and makes everything it
   did **one change**, which a single Undo takes back.

That's all there is to it. Your program never opens a window, reads
Broidy's files or parses a design: it asks the server.

## 1. Make the folder

In Broidy, choose **Extensions › Open Extensions Folder**. That's where
extensions live. Make a folder in it called `frame`.

The folder's name is how Broidy knows the extension: small letters, digits
and dashes are the safe choice.

## 2. Say what it is

In the `frame` folder, make a file called `extension.json`:

```json
{
  "name": "Frame",
  "description": "Sews a frame round what's in the design.",
  "run": ["python3", "frame.py"],
  "changes": true
}
```

- `name` is what the menu calls it.
- `run` is the program to start and its arguments. It's started in the
  extension's own folder, so `frame.py` is the file beside this one.
  (On Windows, Python is often `python` or `py`: write the one that works
  in a terminal there.)
- `"changes": true` says it changes the design. Leave it out and Broidy
  refuses every tool that would change anything: do that for an extension
  that only reads, such as one that counts stitches or writes a report.

Look at the **Extensions** menu: **Frame** is already there. Broidy notices
a new folder within a second; nothing has to be restarted, now or after any
change you make to these files.

## 3. Write the program

Beside `extension.json`, make `frame.py`:

```python
import json
import os
import sys
import urllib.request

URL = os.environ["BROIDY_MCP_URL"]    # where the server answers, for this run
DESIGN = os.environ["BROIDY_DESIGN"]  # what the design goes by there

# (The server is on this computer: never through a proxy.)
OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def call(tool, **arguments):
    """Calls one of Broidy's tools, and gives what it says."""
    message = {
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {"name": tool, "arguments": arguments},
    }
    request = urllib.request.Request(
        URL,
        data=json.dumps(message).encode(),
        headers={"Content-Type": "application/json"},
    )
    with OPENER.open(request, timeout=60) as answer:
        said = json.load(answer)
    if "error" in said:
        sys.exit(said["error"].get("message", "The server refused."))
    result = said["result"]
    text = next((part["text"] for part in result.get("content", []) if part.get("type") == "text"), "")
    if result.get("isError"):
        sys.exit(text)
    try:
        return json.loads(text)
    except ValueError:
        return text


# What's in the design: each object with its bounds,
# [left, top, right, bottom], in millimetres from the middle of the hoop.
design = call("get_design", design=DESIGN)
boxes = [thing["bounds"] for thing in design.get("objects", []) if thing.get("bounds")]

left = min(box[0] for box in boxes) - 4
top = min(box[1] for box in boxes) - 4
right = max(box[2] for box in boxes) + 4
bottom = max(box[3] for box in boxes) + 4

call(
    "add_shape",
    design=DESIGN,
    shape={
        "kind": "rect",
        "center": [(left + right) / 2, (top + bottom) / 2],
        "width": right - left,
        "height": bottom - top,
    },
    stitch={"kind": "satin", "width": 2.5},
    thread="#1B2A49",
    name="Frame",
)
```

The first half, down to `call`, is the same in every extension written in
Python: copy it. It sends one tool call as an HTTP `POST` and gives back
what the tool said, and it ends the program with the tool's own words if
the tool refused.

The second half is the extension: it asks for the design, works out a
rectangle 4 mm clear of everything in it, and adds that rectangle sewn as a
satin line.

Everything is in **millimetres, from the middle of the hoop**, x to the
right and y down.

## 4. Run it

Open a design with something in it (**Get designs** on the start screen has
some), and choose **Extensions › Frame**.

The first time, Broidy asks whether it may run, and shows the command:
an extension is a program, and can do on the computer whatever you can.
It asks again whenever the extension's files have changed, so you'll see
this window often while you're writing one. Press **Run**.

The frame is on the cloth. Press **Undo**: all of it is gone, in one step,
however many tools your program called.

If it didn't work, Broidy says so in a window, with what your program
printed as it failed: a Python error, if that's what it was. The design is
exactly as it was: nothing an extension did stays if it ends badly.

## 5. Ask the person something

A frame 4 mm away in dark blue isn't what everyone wants. Add `params` to
`extension.json`:

```json
{
  "name": "Frame",
  "description": "Sews a frame round what's in the design.",
  "run": ["python3", "frame.py"],
  "changes": true,
  "params": [
    {"id": "margin", "label": "Clear of the design (mm)", "kind": "number", "default": 4, "min": 0, "max": 30},
    {"id": "thread", "label": "Thread color", "kind": "text", "default": "#1B2A49"},
    {"id": "sewn", "label": "Sewn as", "kind": "choice", "options": ["Satin", "Running stitch"]}
  ]
}
```

Now the menu says **Frame…**, and choosing it opens a window with a field
for each. There are four kinds: `number`, `text`, `toggle` (a switch) and
`choice` (a list). A number outside `min` and `max` isn't accepted, so
your program never sees one.

What the person set comes to your program in `BROIDY_PARAMS`, as JSON by
`id`. In `frame.py`, read it after `DESIGN`:

```python
PARAMS = json.loads(os.environ.get("BROIDY_PARAMS") or "{}")
```

and use it in the second half, in place of what was fixed:

```python
margin = float(PARAMS.get("margin", 4))
thread = PARAMS.get("thread") or "#1B2A49"
satin = PARAMS.get("sewn") != "Running stitch"

design = call("get_design", design=DESIGN)
boxes = [thing["bounds"] for thing in design.get("objects", []) if thing.get("bounds")]

left = min(box[0] for box in boxes) - margin
top = min(box[1] for box in boxes) - margin
right = max(box[2] for box in boxes) + margin
bottom = max(box[3] for box in boxes) + margin

call(
    "add_shape",
    design=DESIGN,
    shape={
        "kind": "rect",
        "center": [(left + right) / 2, (top + bottom) / 2],
        "width": right - left,
        "height": bottom - top,
    },
    stitch={"kind": "satin", "width": 2.5} if satin else {"kind": "run"},
    thread=thread,
    name="Frame",
)
```

(In a shell script, each one is also on its own: `$BROIDY_PARAM_MARGIN`,
`$BROIDY_PARAM_THREAD`.)

## 6. Say what happened, and fail politely

Run Frame on an empty design and it fails with a Python error about
`min()`. Say it in words instead, before the `left = …` line:

```python
if not boxes:
    sys.exit("There's nothing to frame yet.")
```

And don't sew outside the hoop. After the four lines that work out the
rectangle:

```python
hoop = design["hoop"]
if right - left > hoop["width"] or bottom - top > hoop["height"]:
    sys.exit("The frame would be bigger than the hoop. Try less room round the design.")
```

Then tell the person what was done, as the program's last line:

```python
print(f"A frame of {right - left:.0f} × {bottom - top:.0f} mm added.")
```

Those are the three ways an extension talks:

| Your program | Broidy |
|---|---|
| prints on **standard output** and ends well | says it in a notice once it's done |
| prints on **standard error** while it works | shows the latest line under "Running…" |
| ends with a status other than 0 | puts the design back as it was, and says what was on standard error as the reason |

`sys.exit("…")` does the last two at once. For something that takes a
while, print where it's got to as it goes:
`print("Star 3 of 12", file=sys.stderr, flush=True)`.

## 7. Give it a button

An extension is always in the menu. It can also have a button: in the bar
over the design, after **Player**, or among the tools down the left. Add to
`extension.json`:

```json
"button": {"place": "bar", "icon": "frame.svg"}
```

and draw the picture, `frame.svg`, in the same folder:

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none"
     stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <rect x="3" y="3" width="18" height="18" rx="2"/>
  <rect x="8" y="8" width="8" height="8" rx="1"/>
</svg>
```

Draw it as Broidy's own icons are drawn and it sits well among them: a
24 × 24 `viewBox`, lines 2 wide with round ends, nothing filled. Only its
shape is used: Broidy paints it in the bar's own color, light or dark.
Leave `icon` out and the button has the picture every extension has.
`"place": "tools"` puts it among the tools instead.

## 8. Give it to someone

Say which version it is and who made it. In `extension.json`:

```json
"version": "1.0",
"author": "Your name"
```

Then:

- **To a friend:** zip the `frame` folder and send the `.zip`. They choose
  **Extensions › Add Extension…** and pick it, without unzipping.
- **To everyone:** add the folder to the
  [`extensions`](../extensions) folder of Broidy's repository with a pull
  request. Once it's in, it's in everyone's **Extensions › Get
  Extensions…**, a press of **Download** away.
  [extensions/README.md](../extensions/README.md) says what one in the
  catalog needs. Change `version` whenever you change it: that's what
  tells Broidy there's an update.

## The whole of it

`frame/extension.json`:

```json
{
  "name": "Frame",
  "description": "Sews a frame round what's in the design.",
  "version": "1.0",
  "author": "Your name",
  "run": ["python3", "frame.py"],
  "changes": true,
  "button": {"place": "bar", "icon": "frame.svg"},
  "params": [
    {"id": "margin", "label": "Clear of the design (mm)", "kind": "number", "default": 4, "min": 0, "max": 30},
    {"id": "thread", "label": "Thread color", "kind": "text", "default": "#1B2A49"},
    {"id": "sewn", "label": "Sewn as", "kind": "choice", "options": ["Satin", "Running stitch"]}
  ]
}
```

`frame/frame.py`:

```python
import json
import os
import sys
import urllib.request

URL = os.environ["BROIDY_MCP_URL"]    # where the server answers, for this run
DESIGN = os.environ["BROIDY_DESIGN"]  # what the design goes by there
PARAMS = json.loads(os.environ.get("BROIDY_PARAMS") or "{}")

# (The server is on this computer: never through a proxy.)
OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def call(tool, **arguments):
    """Calls one of Broidy's tools, and gives what it says."""
    message = {
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {"name": tool, "arguments": arguments},
    }
    request = urllib.request.Request(
        URL,
        data=json.dumps(message).encode(),
        headers={"Content-Type": "application/json"},
    )
    with OPENER.open(request, timeout=60) as answer:
        said = json.load(answer)
    if "error" in said:
        sys.exit(said["error"].get("message", "The server refused."))
    result = said["result"]
    text = next((part["text"] for part in result.get("content", []) if part.get("type") == "text"), "")
    if result.get("isError"):
        sys.exit(text)
    try:
        return json.loads(text)
    except ValueError:
        return text


margin = float(PARAMS.get("margin", 4))
thread = PARAMS.get("thread") or "#1B2A49"
satin = PARAMS.get("sewn") != "Running stitch"

# What's in the design: each object with its bounds,
# [left, top, right, bottom], in millimetres from the middle of the hoop.
design = call("get_design", design=DESIGN)
boxes = [thing["bounds"] for thing in design.get("objects", []) if thing.get("bounds")]
if not boxes:
    sys.exit("There's nothing to frame yet.")

left = min(box[0] for box in boxes) - margin
top = min(box[1] for box in boxes) - margin
right = max(box[2] for box in boxes) + margin
bottom = max(box[3] for box in boxes) + margin

hoop = design["hoop"]
if right - left > hoop["width"] or bottom - top > hoop["height"]:
    sys.exit("The frame would be bigger than the hoop. Try less room round the design.")

call(
    "add_shape",
    design=DESIGN,
    shape={
        "kind": "rect",
        "center": [(left + right) / 2, (top + bottom) / 2],
        "width": right - left,
        "height": bottom - top,
    },
    stitch={"kind": "satin", "width": 2.5} if satin else {"kind": "run"},
    thread=thread,
    name="Frame",
)
print(f"A frame of {right - left:.0f} × {bottom - top:.0f} mm added.")
```

and `frame/frame.svg`, as in step 7.

## Finding your way among the tools

- **Which tools there are, and what each takes.**
  [The server's page](../mcp/README.md#tools) describes them. The server
  itself lists every tool with its arguments: send
  `{"jsonrpc": "2.0", "id": 1, "method": "tools/list"}` in place of a tool
  call and print what comes back.
- **What a tool gives back.** Print it: `print(call("get_design",
  design=DESIGN))` shows in the notice when the program ends. `get_design`
  is the one to start with: the hoop, the threads, and every object with
  its id, its bounds and how it's sewn. `get_object` says everything about
  one.
- **A tool refused.** What it says is why, and usually what it wanted
  instead: `call` above ends the program with those words, and Broidy shows
  them.
- **What an extension can't do.** It works on the one design it was run
  on. It can't open, start or save a design (the person does that), and
  `undo` isn't for it: to take everything back, end with a status other
  than 0. `export` works: it can write a machine's file wherever it's told.

## Where to go from here

- [`extensions/scatter-stars`](../extensions/scatter-stars), the example in
  the catalog: it places things at random clear of what's there, reports
  how far it's got while it works, and has every kind of param.

  ![What Scatter Stars did to a butterfly](images/extension-ran.png)

- [`extensions/embroidery-cost`](../extensions/embroidery-cost), the
  catalog's other one: it only reads the design (no `changes`), asks
  `check_design` for its stitches and its thread, and keeps its window
  (`window`), where **Calculate** shows what the design costs to sew in the
  person's language, numbers and money, from `BROIDY_LANGUAGE`.

- [Extensions for Broidy](extensions.md): everything `extension.json` can
  say, everything your program is told in its environment, and the things
  to keep in mind (running on Windows, proxies, languages).
- [The MCP server's tools](../mcp/README.md#tools): what there is to build
  with.
