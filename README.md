# Broidy

Broidy's embroidery engine, in Rust: shapes in, stitches and machine files
out. It has no window and draws nothing. An app hands it a design and gets
back the stitches to show, check and play, and the file a machine sews.

It's what [Broidy for iPad](https://github.com/monteirohat/broidy-app) is
built on, and Broidy for Mac, Linux and Windows, whose first version is here
too, in `desktop/`.

```rust
use broidy_engine::formats::{self, Format};
use broidy_engine::geom::{Path, Rect, pt};
use broidy_engine::model::{Color, Design, FillStitch, Object, Stitch};
use broidy_engine::{checks, plan};

let mut design = Design::new("patch");
design.add(Object::new(
    Path::rect(Rect::new(pt(-20.0, -10.0), pt(20.0, 10.0))),
    Stitch::Fill(FillStitch::default()),
    Color::rgb(200, 30, 40),
));
let stitches = plan::plan(&design);
assert!(checks::check(&design, &stitches).is_empty());
let file = formats::write(&stitches, Format::Pes, design.settings.lock);
```

## What it does

- **Stitches**: running, satin, blanket and manual along a line; fill,
  contour, appliqué, meander, ripple, cross-stitch, tartan and motif over
  an area; sashiko in ten patterns; a border round anything; a photo sewn
  by its light and dark. Each with its own settings.
- **Sewing order**: the whole design planned as it's sewn, with the joins,
  travel, cuts and thread changes between pieces.
- **Lettering**: text set in fonts of shapes (filled or satin) or of single
  lines (run), straight, on an arc or along a path.
- **Machine files**: DST, EXP (with BERNINA's INF), PES, PEC, JEF, VP3
  and PEN, written and opened again as designs; a Coloreel unit's CSE
  opened too.
- **Threads**: the charts of six makers, and the nearest thread to a
  color.
- **Checks**: what's likely to go wrong when it's sewn: a design bigger
  than its hoop, stitches too long or too short, thread piled up, a satin
  too narrow, letters too small.
- **Its file is an SVG**: a design is kept as a drawing any program opens,
  that also holds the whole design.
- **Shapes**: over a hundred ready to draw with, the catalog of more to
  download, and the shapes found in a drawing or a picture.

Everything is in millimetres, from the middle of the hoop.
[engine/ARCHITECTURE.md](engine/ARCHITECTURE.md) says how it's put together.

## What's here

| Folder | What's in it |
|---|---|
| `engine/` | The engine: the `broidy-engine` crate. |
| `desktop/` | Broidy for Mac, Windows and Linux: the `broidy` app, in its first version. It opens designs and machine files, shows them on the cloth, browses folders of them as pictures, and saves a design as an SVG. It can run the MCP server itself, for an agent on the same computer to draw in the designs that are open. It speaks nine languages: German, English, Spanish, French, Italian, Dutch, Polish, Brazilian Portuguese and Turkish. How it looks is set down in [docs/ui-direction.md](docs/ui-direction.md). |
| `mcp/` | `broidy-mcp`, an [MCP](https://modelcontextprotocol.io) server over the engine, for an agent to draw designs with: see [mcp/README.md](mcp/README.md). |
| `extensions/` | The catalog of extensions to download, in the desktop app's **Get Extensions**: programs of one's own, run from its Extensions menu on the design that's showing. See [extensions/README.md](extensions/README.md); [docs/extensions.md](docs/extensions.md) says how to write one. |
| `shapes/` | The catalog of shapes the apps download from: see [shapes/README.md](shapes/README.md). |
| `designs/` | The catalog of designs to download, in the desktop app's **Get designs**: see [designs/README.md](designs/README.md). |
| `fonts/` | The lettering fonts, and their licenses. |
| `vendor/` | Other people's code kept as it came: VectorCraft's Image Trace, which the engine finds a picture's outlines with. See [vendor/README.md](vendor/README.md). |
| `tools/` | Making the single-line fonts (`linefont`), keeping the shapes' catalog (`shapes`) and the designs' (`designs`), and the thread charts. |

## Building and testing

With Rust installed:

```sh
cargo build --release
cargo test --workspace
cargo run --release -p broidy-desktop   # the desktop app
```

## Credits

The engine is Broidy's own code, and stands on other people's work:
machine file layouts and thread charts from open projects, published
stitch methods, and open fonts. A picture's outlines are found by
[VectorCraft](https://github.com/storytold/vectorcraft)'s Image Trace,
whose code is in `vendor/`, under the MIT License. The list of machines, eighteen
makers' lines of thread, part of Isacord's and Madeira's thread charts and part of what the app says, in English and in its other languages, are from [ZigZag](https://github.com/simpsoka/zigzag),
under the Apache License 2.0. [CREDITS.md](CREDITS.md) says whose, what
was taken or learned from each, and under what license.

## Thanks

To [ZigZag](https://github.com/simpsoka/zigzag), the open source
embroidery editor, and to the people who make it: thank you.

## License

Broidy is open source under the [MIT License](LICENSE). The fonts, the
thread charts and the code in `vendor/` it includes from other projects
stay under their own licenses: see [CREDITS.md](CREDITS.md),
[fonts/licenses](fonts/licenses) and [vendor/README.md](vendor/README.md).
