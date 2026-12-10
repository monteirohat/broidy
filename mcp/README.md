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
| `import_design` | makes a design of an SVG drawing, or of a machine's file (dst, exp, pes, pec, jef, vp3, pen) |
| `get_design` | the design in brief: hoop, cloth, threads, each object with its bounds and stitches |
| `set_design` | its name, hoop, cloth and settings |
| `add_shape` | a rectangle, ellipse, circle, polygon, star, line, SVG path or ready shape, and how it's sewn |
| `add_text` | lettering: level, round an arc or along a line |
| `add_photo` | a picture (PNG, JPEG, BMP, GIF) sewn from its light and dark, in rows or in one wandering line |
| `get_object` | everything about one object |
| `update_object` | its stitch, thread, outline, words, and what the thread does round it |
| `transform_objects` | moves, turns, resizes |
| `remove_objects`, `duplicate_objects`, `reorder_objects`, `arrange_objects` | what they say |
| `add_layer`, `update_layer`, `remove_layer`, `move_to_layer` | layers: what's sewn before what, hidden or locked together |
| `group_objects`, `update_group`, `ungroup_objects` | groups: what's kept together |
| `check_design` | stitches, size, threads, time, and what's likely to sew badly |
| `preview` | a picture of the stitches: the whole hoop, or a part seen closer |
| `export` | the machine's file: dst, exp, pes, pec, jef, vp3, pen |
| `find_thread` | the nearest spool to a color in each maker's chart |
| `list_fonts`, `list_shapes` | the fonts and ready shapes there are |
| `undo` | takes back the last change made here |

The kinds of stitch: run, satin, blanket, border and manual along an
outline; fill, contour, ripple, meander, cross, motif, sashiko, tartan and
appliqué over what it encloses. Each tool says its arguments in full when
an agent lists them.

## In a program of its own

The crate is a library too (`broidy_mcp`), for a program that has designs
of its own and no files to keep them in. It gives the server a `Host`: the
designs there are, one read, one written back, a new one, the last change
taken back. `Session::hosted` makes the session, and `protocol::reply`
answers one message with one, over whatever carries them. Broidy's apps
are such programs: in the desktop app, the plug at the end of the tools'
bar turns the server on, and it answers at an address on the computer
(`http://127.0.0.1:7265/mcp/` and a code), each message a POST.

The tools are then the ones that need no file: `list_designs` says which
designs there are, `new_design` starts one by its name, and every other
tool takes a design's id (or its name) as `design`. A design is read from
the program again after each change, so an answer says what the program
really holds. Importing, exporting, photos, layers and groups aren't
offered there.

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
