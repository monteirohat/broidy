<p align="center">
  <img src="docs/images/icon.png" alt="Broidy's icon: a capybara sewn in tan thread on navy" width="128">
</p>

<h1 align="center">Broidy</h1>

<p align="center">
  Draw machine embroidery on a Mac, on Windows or on Linux.<br>
  See it as the thread it will be sewn in, and save the file your machine reads.
</p>

<p align="center">
  <a href="https://apps.microsoft.com/detail/9njgvbpmpq6j"><img src="https://get.microsoft.com/images/en-us%20dark.svg" alt="Download from the Microsoft Store" height="54"></a>
  <a href="https://apps.apple.com/app/broidy/id6844669060"><img src="https://toolbox.marketingtools.apple.com/api/badges/download-on-the-app-store/black/en-us?size=250x83" alt="Download on the App Store" height="54"></a>
</p>

<p align="center">
  <a href="https://github.com/monteirohat/broidy/releases/latest">Download the latest version</a> ·
  <a href="docs/tools/README.md">Documentation</a> ·
  thirteen languages · free, no account ·
  <a href="LICENSE">MIT License</a>
</p>

Broidy is an open source embroidery editor. You draw a design, see it as
the thread it will be sewn in, watch it sew a stitch at a time, and save
the file your machine reads.

This repository is **Broidy for Mac, Windows and Linux**, and the engine
under it: the part that turns shapes into stitches, which
[Broidy for iPad](https://github.com/monteirohat/broidy-app) is built on
too.

![Broidy's work area: a heart patch as the thread it's sewn in, the tools down the left, and the Layers, Sequence and Stitch panels down the right](docs/images/work-area.png)

## Get it

- **Windows:** get it from the
  [Microsoft Store](https://apps.microsoft.com/detail/9njgvbpmpq6j). It
  installs without Windows asking whether you're sure, and the store
  keeps it up to date.
- **iPad:** get [Broidy for iPad](https://apps.apple.com/app/broidy/id6844669060)
  from the App Store.
- **Mac, Windows and Linux:** every version is on the
  [Releases](https://github.com/monteirohat/broidy/releases) page.

| System | File | To start it |
|---|---|---|
| Mac (Apple silicon and Intel, macOS 11 or later) | `Broidy-…-macos.dmg` | Open it and drag **Broidy** to Applications. |
| Windows (64-bit) | `Broidy-…-windows-x64-setup.exe` | Open it. It installs Broidy and puts it in the Start menu. |
| Linux (x86-64) | `broidy-…-linux-x86_64.tar.gz` | Unpack it and run `./broidy`. Its `README.txt` says how to add it to your applications. |

The Mac and Windows have a zip too. `Broidy-…-macos.zip` is the same Mac
app, zipped. `Broidy-…-windows-x64.zip` needs no installing: unzip it and
open **Broidy.exe**.

**Broidy updates itself.** When a newer version is out, Broidy downloads
it while you work, and **Relaunch to Update** shows in its bar. Press it,
and Broidy puts the new version in place and opens again, with your
designs as they were, saved or not. If the new version doesn't start, the
one before is put back (but where the Windows installer put Broidy).
Settings can leave the download for later: then **Update** shows, and
downloads when you press it. (Versions up to 0.2.2 open the release's
page instead. Get the newer file there, once.)

<details>
<summary>If the system asks whether you're sure</summary>

The first time you open Broidy, the system may ask whether you're sure.

- **Windows** asks for the files above, which aren't signed. (The store's
  copy is.) In the blue window, choose **More info**, then **Run anyway**.
- **Mac** asks for a version that wasn't signed and checked by Apple.
  Open it once. Then go to **System Settings › Privacy & Security**,
  where it says Broidy was blocked, and choose **Open Anyway**.

</details>

You can also build it yourself: see [Building and testing](#building-and-testing).

## What the app does

Here is what you can do with Broidy. The links lead to the guides, which
go into the detail.

### Your designs

Broidy opens on your designs.

- Open a design you've worked on, or start a **New** one.
- **Gallery** shows any folder of embroidery files as pictures.
- **Get designs** has ready designs to download, open and change.

![The start screen with the designs downloaded from the catalog](docs/images/start.png)

### Drawing

The tools are down the left of the window, and what you draw is shown
sewn as you draw it. [The tools](docs/tools/README.md) has a page for
each one, with pictures.

To draw:

- **Running stitch**, **Satin stitch**, **Fill stitch** and the **Brush**
  draw by hand. The Brush has ten styles, from a tapered satin to grass,
  stars and hearts.
- **Satin Column** builds a satin between two sides. **Blob Brush**
  paints a fill. **Border** sews a border round an object.
- **Pen** and **Curvature** place points for exact lines and curves.
  **Line**, **Rectangle**, **Ellipse**, **Polygon** and **Star** draw
  shapes.
- **Shapes** adds one of over a hundred ready-made shapes, with more to
  download.
- **Repeat** copies what's picked in a row, round a circle, as a
  kaleidoscope or mirrored. The copies change when the original does.

To change what you drew:

- **Select** moves, resizes and turns it. Drag the ball in a shape's
  corner to round its corners.
- **Nodes** reshapes an outline by its points. **Rotate** turns about a
  point you click. **Scissors** cuts a line in two, and the **Eraser**
  rubs out.
- Right-click an object to change its stitch, its thread or its place in
  the order, or to cut, copy, paste, duplicate, delete, group, lock or
  hide it.
- What you move lines up with the other objects, and with guides you drag
  out of the rulers.
- Click an object twice to see its needle points. Move one, or several
  together, where a stitch lands badly.

![A stroke in each of the Brush's ten styles: Round, Tapered, Calligraphy, Feathered, Bristles; Scribble, Grass, Stars, Hearts, Leaves](docs/tools/images/brush-styles.png)

### Stitches and threads

Every object has its own thread, and its own stitch with that stitch's
settings in the **Stitch** panel.

- **Fill**, in four styles: tatami, natural, fur and thread painting.
- **Satin**, **Run**, **Blanket** and **Manual** along a line.
- **Couching**, which holds a yarn down along a line, or in rows over a
  shape, for a machine's couching foot.
- **Contour**, **Ripple**, **Meander**, **Cross-stitch**, **Tartan**,
  **Motif** and **Sashiko** over an area.
- **Appliqué**, and a **Border** round anything.
- **Flow Run**, which fills a shape with loose strokes, like fur, hair or
  feathers.
- A library of patterns to work into a fill or along an outline, and
  patterns you draw yourself.
- Threads from 24 makers' charts, or colors of your own.

### Lettering

Type words straight, round an arc, or along a line you drew. See
[Type](docs/tools/type.md) and [Type on a Path](docs/tools/type-on-a-path.md).

- Use fonts of filled or satin letters, or single-line fonts sewn as a
  running stitch. Satin letters are divided into straight pieces at
  their corners, so no thread piles up there.
- The list of fonts shows each name in its own font. **Browse Fonts**
  tries your words in a font, at their true size against the hoop. It
  leaves out fonts that are missing letters of your words.
- A design keeps the shape of its letters. It opens and sews on a
  computer that doesn't have the font.
- In satin letters, thread carried from one part to the next is hidden
  or cut, so none lies over what's already sewn. Letters like I, H, E, K
  and X are sewn in one length of thread, with no cut.
- Where the satin columns of a letter or a shape meet, a line shows the
  join. Drag it, add one or delete one.
- **Set Order** chooses which part of a letter lies on top. **Split into
  Columns** makes each part an object of its own.
- **Create Outlines** turns lettering into shapes to reshape.
  **Restore Lettering** turns them back into lettering.

### Smart Objects

A Smart Object is made from a few choices. Resize it and it's made again
to suit its size: simpler when small, with more detail when large, so it
sews cleanly. You'll find them behind **Shapes** in the tools.

- The [Eye Generator](docs/tools/eye-generator.md) draws an eye for a
  toy, an animal, a person or a character. Choose one of seven styles or
  sixteen presets, from a tiny teddy bear's eye to a snake's. Set its
  white, iris, pupil, highlights, outline and lashes in the Stitch panel.
  Drag the handle on its iris to make it look another way.
- An open eye can wear an expression (Happy, Sad, Angry, Surprised,
  Sleepy, Curious or Friendly), as strongly as you like. Add an eyebrow
  that moves with it, and shading under a person's upper lid.
- The iris can have a pattern (Radial, Natural Fibres, Spiral, Two-Tone
  or Irregular Fibres), a ring round the pupil and a rim line of any
  width. The pupil can also be a level slit or a rounded bar.
- A [sampler to sew](docs/samples/eye-sampler.svg) shows every style at
  each size, every preset, the patterns, pupils and expressions, and a
  pair.
- **Generate Pair** makes an eye a pair of eyes. The two are moved,
  turned, resized and set together, lit from the same side and looking
  the same way. Set how far apart they are, set each eye its own way, or
  **Unlink Pair** to get two eyes of their own.
- **Save as Preset** keeps an eye as you set it, under a name you
  choose. It's listed under **My presets**, where you can rename or
  delete it.
- The [Flower Generator](docs/tools/flower-generator.md) draws a daisy, a
  wildflower, a forget-me-not, a cherry blossom, a sunflower, a rose, a
  peony or a tulip, or one of eleven presets. Set its petals, center,
  border, stem and leaves, in your own threads or one of five palettes.
  Drag its handles on the cloth to change its size, its petals, its
  center and its stem.
- Give a flower rings of petals, or curl them in a spiral or stand them
  in a cup; wave or scallop their edges, shade them with fibers, sew its
  center as seeds, stamens or a spiral, and vein its leaves. **One
  Petal** sets a single petal longer, wider, turned, shaped or in its
  own thread, and **Reset Petal** makes it like the rest again.
- **Convert to Editable Paths** turns an eye or a flower into its parts,
  to change one by one.

![The Eye Generator's presets, each drawn as it's sewn](docs/tools/images/eye-generator-presets.png)

### Pictures into stitches

Open a picture (PNG, JPEG, BMP or GIF) and choose how it's sewn. You can
crop it first to the part you want.

- **Photo** sews it from its light and dark. It's sewn as rows that are
  wide where it's dark, or as one line of running stitch that loops
  closer where it's dark.
- **Shapes** traces it into filled shapes, one for each color, in up to
  16 threads. Thin parts become satin columns or running stitch. You can
  smooth out its grain first, and adjust the hue, saturation and
  brightness of its colors.
- **Lines** makes a line drawing in one thread. It follows the middle of
  the picture's dark strokes, or the borders between its colors, and is
  sewn as a running stitch, a bean stitch or a satin.
- **Remove background** leaves as bare cloth the color round the
  picture's edge, or everything but its subject.
- The subject is found by the Mac's own Vision, on macOS 14 and later.
  Elsewhere it's found by the BiRefNet model, downloaded once (224 MB)
  the first time you ask for it.
- Or lay a picture under the design to draw over, with
  **Reference Image…** in the Layers panel.

### Seeing it sewn

The cloth shows the design as it will come off the machine.

- See it as shapes, as thread, as realistic yarn with its plies, or as
  stitch lines with every needle point.
- Preview it on any of seventeen fabrics.
- The **Sequence** panel lists the sewing order, color by color. The
  **Gantt Chart** shows the same order against time, as near as one
  stitch.
- The **Player** sews it for you first, a stitch at a time, as fast or as
  slow as you like. It marks the jumps, trims, stops and color changes.
- The **Density Heatmap** shows where the thread piles up.

![The player part of the way through a badge](docs/images/player.png)

### Checks before sewing

The **Issues** list says what's likely to go wrong at the machine, and
where.

- It finds problems such as stitches too long or too short, a satin too
  narrow, or a design bigger than its hoop.
- Ignore an issue you don't mind, or close a gap between two fills, from
  the list itself.
- With [an AI assistant](#an-ai-assistant) set up, ask it to fix one
  issue, or press **Fix All** to fix every one.

### Files

Broidy saves a design as an SVG. Any drawing program opens it, and it
holds the whole design. Broidy also opens and writes the files that
embroidery machines read.

| | Opens | Saves or exports |
|---|---|---|
| Machine files | DST, EXP, PES, PEC, JEF, VP3, PEN, Coloreel's CSE, Zeng Hsing's ZHS | DST, EXP (with BERNINA's INF), PES, PEC, JEF, VP3, PEN |
| Drawings | SVG: Broidy's own, other programs' drawings, and Ink/Stitch's, sewn as its settings say | SVG, Broidy's own |
| Pictures | PNG, JPEG, BMP, GIF | PNG, transparent or on its fabric |
| Worksheet | | a web page (HTML) or a PDF |

- Broidy knows over a hundred machines, and their hoops. A machine file
  opens in the smallest hoop of your machine that holds it.
- Thread names come with the file: an EXP's from the thread list beside
  it, and a VP3's and a newer PES's from the file itself. A VP3 you
  export keeps them too.
- A VP3 with several designs opens with all of them, each a group of its
  own.
- A file cut short, like a download that stopped part way, opens with
  the stitches it has, and says so.
- **Export Sizes…** writes the design in several sizes at once, one for
  each hoop you choose, with its stitches worked out again for each. They
  all come in one zip.
- Cut, Copy and Paste work within a design and between designs. Paste
  also takes a drawing copied in another program. Words in it set in a
  single-line font are sewn along their strokes.
- **File › Import…** adds a drawing or a machine file to the design
  that's open, as a group of its own, in the file's threads.

The detail is in [Files](docs/ui-direction.md#files), in the UI
direction.

### Sending to the machine

**Send** in the bar opens **Send to Machine**. It sends the open design,
or several at once, as the file your machine reads.

- Over the network, to a Brother or Baby Lock machine with Wireless LAN,
  as Brother's Design Database Transfer does.
- Onto a USB drive, or a machine that shows up as a drive on its USB
  cable.

Sending over the network was tried on a Brother Innov-is NV880E. The
other machines with Wireless LAN speak the same way, but haven't been
tried one by one. The detail is in
[Sending to a machine](docs/ui-direction.md#sending-to-a-machine).

### Printing

**File › Print** has two choices.

- **Template…** prints the design at its real size, to place the hoop
  by. The sheet has an outline to cut along, a cross through the middle,
  and rulers. Print it at 100%, check the rulers against a real one, and
  lay it on the cloth where the design goes.
- The template is on A4 or Letter, in color or in black and white. Save
  it as a PDF, or print it straight away.
- A design is never made smaller to fit the paper. If it doesn't fit,
  Broidy says what would, such as a narrower margin or the other paper.
  A design larger than either paper is printed on several pages, to tape
  together.
- **Worksheet…** prints the production worksheet. It has the design's
  size, hoop, stitches, threads and time, a picture of its stitches, and
  a row for each thread in the order they go on. Export writes the same
  pages as a PDF.

The detail is in
[Printing a placement template](docs/ui-direction.md#printing-a-placement-template)
and [Printing the worksheet](docs/ui-direction.md#printing-the-worksheet).

### An AI assistant

Broidy has no AI assistant of its own. It works with one you have,
Codex, Claude Code or Antigravity, which draws in Broidy while you watch.

- In the **Agent** panel, say what you want. The assistant works on the
  design in front of you, a step at a time.
  [An AI assistant in Broidy](docs/ai-assistant.md) takes you from
  nothing installed to your first request.
- **View › Ask Agent…** opens the panel, ready to type in.
- **Annotate** puts comments on the cloth. Click to pin one, or drag to
  mark an area. A comment on an object moves with it, and your comments
  go with your next message.
- Ask for art in one of nine styles, like "a sitting cat in flat design",
  and it draws the whole piece for embroidery. See
  [Art drawn by an AI assistant](docs/drawing-art.md).
- It makes and sets eyes, pairs of eyes and flowers as the Eye and
  Flower Generators do.
- An assistant connected to the MCP server can show you how something
  is done. A pointer of its own takes the tools and presses the
  controls in Broidy's window, a step at a time. A bar over the cloth
  pauses the lesson, steps through it, goes back and ends it.
- In the Agent panel, ask to be taught ("teach me to…") or turn on
  Teaching Mode, the cap beside Send. A teacher answers with a lesson
  in your own design. It never changes the design any other way.
- Asked how something is done, the assistant may offer a card: Teach
  me, or Do it.
- A lesson is tried out of sight first, on a copy of your design.
  A step that can't be done is put right before you see it.
- After a long lesson the teacher looks at how it came out, and puts
  it right if it isn't what you asked. End or Stop stops that too.
- The teacher picks each thread from the thread chart you use, the
  nearest to the color it wants, and shows where it found it.
- Split, on the lesson's bar, shows the lesson on a copy beside your
  own design. Yours stays as it is, to try each step on.
- Update makes your design the teacher's. Undo takes it back.
- Ask to practise, and the lesson opens in Split by itself.
- Each lesson leaves a card in the chat. Open plays it again later.
- Video…, on the lesson's bar or on a kept lesson's card, saves the
  lesson as a video: an MP4 on a Mac, a GIF anywhere. It's made out of
  sight while you go on working.
- The video is as wide as the window, or shaped for a phone: square,
  portrait or vertical. Each step's words are over it.
- The video is paced to about a minute. Its camera comes in where
  the teacher stays at a panel or a menu, and waiting is left out.
- A lesson that can't be made a video out of sight is recorded in the
  window: it plays by itself there, and Escape gives the video up.
- Ask the Teacher, on the lesson's bar, stops the lesson for a
  question. The answer shows on the bar, or the lesson is put right.
- Give the teacher a picture, and it shows how to draw it. The picture
  is laid on the cloth, and each part is drawn over it, point by point.
- The picture is a file on your computer. Nothing is downloaded.
- The assistant draws through Broidy's [MCP server](mcp/README.md),
  which the app runs itself.

### Extensions

An extension is a small program, yours or someone else's, that works on
the open design. Run it from the **Extensions** menu, or from a button
of its own.

- **Extensions › Get Extensions…** lists the ones there are to download.
  One scatters stars over the hoop. Another works out what a design costs
  to sew, for one piece or a whole order.
- Writing one takes a text editor and a quarter of an hour. See
  [Writing an extension for Broidy](docs/writing-an-extension.md).

![An extension that scatters stars, after it ran on a butterfly; its button is in the bar](docs/images/extension-ran.png)

### Languages

Broidy speaks thirteen languages: German, English, Spanish, French,
Italian, Dutch, Polish, Brazilian Portuguese and Turkish, and since
0.4.1 Russian, Japanese, Chinese (Simplified) and Korean. Japanese,
Chinese and Korean are drawn in your computer's own font for them, and
are offered where it has one. It comes in light and in dark.

## Guides

| Guide | What it covers |
|---|---|
| [The tools](docs/tools/README.md) | Every tool in the tools' bar: what it does, how it's used and what its bar sets, with pictures. |
| [An AI assistant in Broidy](docs/ai-assistant.md) | Setting up an assistant and asking it for a design. |
| [Art drawn by an AI assistant](docs/drawing-art.md) | Asking for a piece of art in one of nine styles, what happens while it's drawn, and the guides themselves. |
| [Extensions for Broidy](docs/extensions.md) | Installing, managing and running extensions, and everything one can say and is told. |
| [Writing an extension for Broidy](docs/writing-an-extension.md) | A first extension, step by step. |
| [The MCP server](mcp/README.md) | The tools an agent, or an extension, draws with. |
| [Visual identity and UI direction](docs/ui-direction.md) | How the desktop app looks and behaves, in full. |
| [The engine's architecture](engine/ARCHITECTURE.md) | How the engine is put together. |
| [Contributing](CONTRIBUTING.md) | Building, testing and sending a pull request. |

## For developers

Broidy is a Rust workspace: the engine, the desktop app (built with
egui), the MCP server, and the catalogs and tools around them.

### The engine

Under the apps is Broidy's embroidery engine, in Rust: shapes in,
stitches and machine files out. It has no window and draws nothing. An
app hands it a design and gets back the stitches to show, check and
play, and the file a machine sews.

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

What it does:

- **Stitches.** Every stitch in
  [Stitches and threads](#stitches-and-threads), each with its own
  settings, and a photo sewn by its light and dark.
- **Sewing order.** The whole design planned as it's sewn, with the
  joins, travel, cuts and thread changes between pieces.
- **Lettering.** Text set in fonts of shapes (filled or satin) or of
  single lines (run), straight, on an arc or along a path.
- **Machine files.** DST, EXP (with BERNINA's INF), PES, PEC, JEF, VP3
  and PEN, written and opened again as designs. Coloreel's CSE and Zeng
  Hsing's ZHS are opened too.
- **Threads.** 24 makers' thread charts, and the nearest thread to a
  color.
- **Checks.** What's likely to go wrong when it's sewn: a design bigger
  than its hoop, stitches too long or too short, thread piled up, a satin
  too narrow, letters too small.
- **Smart objects.** The eye and the flower, made again to suit their
  size.
- **Its file is an SVG.** A design is kept as a drawing any program
  opens, that also holds the whole design.
- **Shapes.** Over a hundred ready to draw with, the catalog of more to
  download, and the shapes and lines found in a drawing or a picture.

Everything is in millimetres, from the middle of the hoop.
[engine/ARCHITECTURE.md](engine/ARCHITECTURE.md) says how it's put
together.

### What's here

| Folder | What's in it |
|---|---|
| `engine/` | The engine: the `broidy-engine` crate. |
| `desktop/` | Broidy for Mac, Windows and Linux: the app. It runs the MCP server itself, so an agent on the same computer, or an extension, can draw in the designs that are open. [docs/ui-direction.md](docs/ui-direction.md) sets down how it looks and behaves. |
| `mcp/` | `broidy-mcp`, an [MCP](https://modelcontextprotocol.io) server over the engine, for an agent to draw designs with. See [mcp/README.md](mcp/README.md). |
| `extensions/` | The catalog of extensions in the app's **Get Extensions…**. See [extensions/README.md](extensions/README.md), and [docs/writing-an-extension.md](docs/writing-an-extension.md) to write one. |
| `shapes/` | The catalog of shapes the apps download from. See [shapes/README.md](shapes/README.md). |
| `designs/` | The catalog of designs in the app's **Get designs**. See [designs/README.md](designs/README.md). |
| `fonts/` | The lettering fonts, and their licenses. |
| `vendor/` | Other people's code kept as it came: VectorCraft's Image Trace, which the engine finds a picture's outlines with. See [vendor/README.md](vendor/README.md). |
| `docs/` | The guides, and the pictures in them. |
| `tools/` | Making the single-line fonts (`linefont`), keeping the catalogs of shapes (`shapes`), designs (`designs`) and extensions (`extensions`), and the thread charts. |

### Building and testing

With [Rust](https://rustup.rs) installed (1.95 or later):

```sh
cargo run --release -p broidy-desktop   # the desktop app
cargo test --workspace                  # every test
```

On Linux, the build needs a few of the system's packages.
[CONTRIBUTING.md](CONTRIBUTING.md#building) lists them.

- **Releases.** `bash desktop/package.sh <version>` puts what was built
  for release into the file people download, on the system it's run on.
  The [Release workflow](.github/workflows/release.yml) does that on all
  three systems when a version's tag is pushed. Its first lines say how a
  version is released, and what it needs to sign the Mac's app.
- **Security.** The [Audit workflow](.github/workflows/audit.yml) looks
  up every crate in `Cargo.lock` in the [RustSec](https://rustsec.org)
  advisory database with `cargo audit`. It runs once a week, on every
  push to `main` that changes `Cargo.lock` or a `Cargo.toml`, and when
  run by hand. It fails on a crate with a vulnerability.
  `cargo update -p <crate>` most often moves it on to the version with
  the fix.
- **Pictures.** The pictures on this page and in the guides are taken
  from the app itself, by tests.
  `cargo test -p broidy-desktop --test screens the_pictures_the_readme_shows -- --ignored`
  takes the ones in `docs/images` again.
  `BROIDY_DOCS=write cargo test -p broidy-desktop --test docs -- --ignored`
  takes the tools' pages' pictures again.

## Contributing

Bugs put right, designs, shapes, extensions and translations are all
welcome. [CONTRIBUTING.md](CONTRIBUTING.md) says how. Found something
wrong, or want something it doesn't do?
[Open an issue](https://github.com/monteirohat/broidy/issues).

## Credits

The engine is Broidy's own code, and stands on other people's work:
machine file layouts and thread charts from open projects, published
stitch methods, and open fonts.

- A picture's outlines are found by
  [VectorCraft](https://github.com/storytold/vectorcraft)'s Image Trace,
  whose code is in `vendor/`, under the MIT License.
- A picture's subject is found, where the Mac's Vision can't, by
  [BiRefNet](https://github.com/ZhengPeng7/BiRefNet) (Zheng Peng and
  others, MIT License). Its authors' own model file is downloaded when
  it's asked for, and isn't shipped with the app. It's run by
  [tract](https://github.com/sonos/tract).
- The list of machines, eighteen makers' lines of thread, part of
  Isacord's and Madeira's thread charts and part of what the app says, in
  English and in its other languages, are from
  [ZigZag](https://github.com/simpsoka/zigzag), under the Apache License
  2.0.

[CREDITS.md](CREDITS.md) says whose, what was taken or learned from each,
and under what license.

## Thanks

To [ZigZag](https://github.com/simpsoka/zigzag), the open source
embroidery editor, and to the people who make it: thank you.

## License

Broidy is open source under the [MIT License](LICENSE), copyright The
Broidy authors. The fonts, the thread charts and the code in `vendor/` it
includes from other projects stay under their own licenses: see
[CREDITS.md](CREDITS.md), [fonts/licenses](fonts/licenses) and
[vendor/README.md](vendor/README.md). The parts the Credits above name
as under the Apache License 2.0 stay under it, and the MIT License
doesn't cover them. That license's text is in
[engine/src/machines/LICENSE-APACHE.txt](engine/src/machines/LICENSE-APACHE.txt).
