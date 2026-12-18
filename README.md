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
  nine languages · free, no account ·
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

On Windows, get it from the Microsoft Store: it installs from there
without Windows asking whether you're sure, and the store keeps it up
to date.

<a href="https://apps.microsoft.com/detail/9njgvbpmpq6j"><img src="https://get.microsoft.com/images/en-us%20dark.svg" alt="Download from the Microsoft Store" height="54"></a>

On an iPad, get Broidy for iPad from the App Store.

<a href="https://apps.apple.com/app/broidy/id6844669060"><img src="https://toolbox.marketingtools.apple.com/api/badges/download-on-the-app-store/black/en-us?size=250x83" alt="Download on the App Store" height="54"></a>

Each version is also on the [Releases](https://github.com/monteirohat/broidy/releases)
page, for the three systems:

| System | File | To start it |
|---|---|---|
| Mac (Apple silicon and Intel, macOS 11 or later) | `Broidy-…-macos.dmg` | Open it and drag **Broidy** to Applications. (`Broidy-…-macos.zip` is the same app, zipped.) |
| Windows (64-bit) | `Broidy-…-windows-x64-setup.exe` | Open it: it installs Broidy and puts it in the Start menu. (`Broidy-…-windows-x64.zip` is the app with nothing to install: unzip it and open **Broidy.exe**.) |
| Linux (x86-64) | `broidy-…-linux-x86_64.tar.gz` | Unpack it and run `./broidy`; its `README.txt` says how to have it among your applications. |

From then on Broidy updates itself: once there's a newer version,
**Update** shows in its bar; press it, and Broidy downloads it, puts it
in its own place and opens again. (Versions up to 0.2.2 show the
release's page instead: get the newer file there, once.)

The first time you open it, the system may ask whether you're sure:

- **Windows**, for the files above (they aren't signed; the store's
  copy is): in the blue window, choose
  **More info**, then **Run anyway**.
- **Mac**, for a version that wasn't signed and checked by Apple: open it
  once, then go to **System Settings › Privacy & Security**, where it says
  Broidy was blocked, and choose **Open Anyway**.

Or build it yourself: see [Building and testing](#building-and-testing).

## What the app does

**It starts on your designs.** The ones you've worked on, a gallery of any
folder of embroidery files as pictures, and **Get designs**: ready designs
to download, open and change.

![The start screen with the designs downloaded from the catalog](docs/images/start.png)

**You draw with stitches.** Running stitch, satin, satin columns, fills,
borders, a brush in ten styles, a pen for curves, rectangles, ellipses,
polygons and stars drawn out in line with what's there, over a hundred ready
shapes, and lettering: straight, round an arc or along a line you drew.
What's drawn is repeated in a row, round a circle, as a kaleidoscope or
mirrored, and the copies follow the one they're of when it's changed.
A shape that's picked has a ball in each of its corners: drag one in and
the corners round, drag it back out and they're sharp again; with Option
(Alt) held, that corner alone rounds, each corner keeping its own radius,
and the corners whose nodes are picked with Nodes are taken off alone,
rounded, bitten out or cut across.
A polygon's sides and a star's points are set after it's drawn too, in
the bar under the cloth or the Path panel, where a polygon is made a star
and a star a polygon. Where the satin columns found
in a shape or in lettering meet shows as a line across it, with the
arrow or with Nodes in hand: drag it, or
either end along the outline, to change where one column ends and the
next begins, add one with a right-click, and click one to pick it and
delete it with the Delete key or the right-click menu; a letter
keeps its own when the words are typed again.
What's picked is turned about a point you put with a click, with the
Rotate tool: how far is said beside the pointer as you drag, Shift keeps
it to steps of 45°, and Option (Alt) held as you let go turns a copy and
leaves what was picked where it was. Its bar under the cloth turns it by
an angle you type, with Enter, or turns a copy by it, with Copy.
A right-click on an object brings up a menu to change its stitch; to
cut, copy, paste, duplicate and delete it; to group, lock and hide it; to bring it to the front or send it to the back; and to sew it
in another of the design's threads. Paste from that menu puts what's
pasted where you right-clicked.
The **Eye Generator**, the first of the **Smart Objects** in the tools'
bar, draws an eye for a toy, an animal or a character: cute, animal,
cartoon, realistic, anime, a cat's or sleeping, or one of sixteen presets
from a tiny teddy bear's to a snake's, each shown drawn before you make
it, its white, iris, pupil, highlights, outline and lashes set in the
Stitch panel: an iris shaded from one thread to another in long and
short stitches, the line round its rim and its fibers, a slit for a
pupil, lashes under the eye, the crease over a person's upper lid. Drag
the handle on its iris and it looks there, how far across and down said
beside the pointer as you drag. It stays an eye: resized,
it's made again to suit its size, simpler when small and with more
detail when large, so it sews cleanly, and **Convert to Editable Paths**
leaves it as its parts to change one by one.
The **Flower Generator**, beside it, draws a flower: a daisy, a
wildflower, a forget-me-not, a cherry blossom or a sunflower, or one of
seven presets, each shown drawn before you make it; its petals, center,
border, stem and leaves, how they're sewn and in what threads (or one of
five palettes) set in the Stitch panel. Each petal is a layer of its own,
the thread running on from one to the next under the center, and like
the eye it's made again to suit its size, from 5 mm to 35 mm and more;
a sampler of every style at six sizes is in `docs/samples`. Picked, a
flower has small handles on the cloth to drag: its head's size, how long
its petals are, its center's size and where it sits, and its stem's
length and curve, the Stitch panel following as you drag and a flower
still when you let go.
Every object has its stitch, with that stitch's own settings, and its
thread, from the charts of the makers. Click an object twice and its
needle points show, to be moved where a stitch lands badly, one at a
time or several together, picked with Shift or a band and dragged or
moved with the arrow keys. A photo can be sewn from its light
and dark; a picture can be laid under the design to draw over, or traced
into shapes, cropped first to the part you want, its grain smoothed out
and its colors' hue, saturation and brightness adjusted; or into lines,
a line drawing in one thread: down the middle of its dark strokes, or
along the borders between its colors, the short ones left out and the
rest smoothed, sewn as a running stitch, a bean stitch or a satin, the
nearest next. Each way its
background can be left as cloth: the color round its edge, or all but
its subject, however busy the ground behind it, found by the Mac's own
Vision (macOS 14 and later) or elsewhere by the BiRefNet model,
downloaded once (224 MB) the first time it's asked for.

The list of fonts says each font's name in the font itself, and **Browse
Fonts** tries your words out in one, at their true size against the hoop,
before you use it, leaving out the fonts missing letters of your words
(an ã, a ł) with a button to show them, each marked with the letters it
hasn't. A design keeps the shape of its lettering, so it opens
and sews on a computer that hasn't the font; **Create Outlines** makes
lettering its letters, each a shape of its own in a group, to reshape by
its nodes as any other, and **Restore Lettering** makes a letter of one
again. Where the parts of a letter in satin meet, **Set Order** lets you
click them in the order they're sewn, so you choose which lies on top,
and **Split into Columns** makes each of them an object of its own, cut
where you've set the joins, to
cut the thread after and sew as you would by hand, piece by piece, and to
reshape by the nodes of its two sides. Lettering in satin picked with
the arrow shows the path of its satin: each column's two sides, lines
across as the stitches lie, and its ends. Thread
carried from one part of a satin to the next is hidden under a part still
to be sewn, or cut: none lies over what's sewn already. A bar the stem
meets in its middle is sewn in two halves from there, as by hand, so a
letter like an I is one length of thread with no cut; and columns that
branch are sewn as one walk over them all, out under each and back over
it in satin, so an H, an E, a K or an X is one length of thread too.
What you move or resize is taken into line with the
other objects, with a line showing where their sides or middles meet. Cut,
Copy and Paste work on what's picked, within a design and from one to
another, and Paste takes a drawing copied in another program too: words
in it set in a font of single lines are sewn along their strokes, even a
lone I or hyphen. Words
picked with the arrow are typed again where they lie at two clicks, an arc
of them is as gentle as you set it, and what's picked is put in the hoop's
middle both ways or one way alone.

**You see what will be sewn.** The cloth shows the design as shapes, as
thread (plainly, or as yarn with its plies) or as stitch lines with every
needle point. The **Sequence** panel is the order it's sewn in, color by
color, and can be seen as a chart against time, zoomed in as near as a
stitch, with the player's needle on it while the player is open. A
heatmap shows where the thread piles up. The **Issues** list says what's
likely to go wrong at the machine, and where: stitches too long or too
short, a satin too narrow, a design bigger than its hoop. One you don't
mind is ignored, and a gap between two fills is closed, from the list
itself; with an AI assistant set up (below), it's asked from there to put
one right, or with **Fix All** every one the list tells of at once.
**Guides** are dragged out of the rulers and turned with Shift, and
what's moved or resized is taken to them.

**The player sews it for you first**, a stitch at a time, as fast or as
slow as you like, with the jumps, trims, stops and color changes marked.

![The player part of the way through a badge](docs/images/player.png)

**It opens and writes machines' files.** DST, EXP, PES, PEC, JEF, VP3 and
PEN, for the machines of the makers it knows, each with its hoops (a file
opens in the smallest hoop of your machine that holds it, an EXP in
the colors and the threads' names of the list beside it, a VP3 and a
PES from Brother's software in the threads' names they keep (a VP3
you export keeps them too), and a VP3
that holds several designs with every one of them where the file puts
it, each a group of its own to move apart); a
production worksheet to print; and its own file, which is an SVG any
drawing program opens. An SVG made with Ink/Stitch, the embroidery
extension for Inkscape, opens sewn as Ink/Stitch's settings in it say:
its running stitches, satin columns and fills with their underlay, the
thread cut and the machine stopped where its commands say, and what has
nothing like it here sewn with the nearest stitch there is, and said. **Export Sizes** hands a design over in several
sizes at once: for each hoop you choose, the design as large as goes in
it, its stitches worked out again for that size, all in one zip.

**It sends them to the machine.** **Send** takes the design that's open,
or several at once, to a machine on your network (Brother's and Baby
Lock's with Wireless LAN, as their Design Database Transfer does) or
onto a USB drive, written as the file that machine reads. Sending over
the network was tried on a Brother Innov-is NV880E; the other machines
with Wireless LAN speak the same way, and haven't been tried one by one.

**It prints a template to place the hoop by, and the worksheet.** File ›
Print › **Template…** makes one sheet of the design at its real size, with an
outline round it to cut along (the design's own contour, or a rectangle,
as far from the stitches as you set; round the outside alone, not round
a hole in the design or what's inside it), a cross through its middle
and rulers as long as the design: print it at 100%, check the rulers
with a real one, and lay it on the cloth where the design is to go. A4
or Letter, in color or in black alone, saved as a PDF or printed
straight away with your computer's own printing. A design that doesn't
fit the paper is never made smaller: Broidy says what would fit, a
narrower margin or the other paper, with a button that sets it; and one
larger than either paper at any margin is printed on several pages,
upright or on their side, whichever takes fewer, each named (A1, A2,
B1…) with a small map of them, going 10 mm over the next, with lines to
cut along and to tape the next one on; pages with nothing of the design
on them are left out. File ›
Print › **Worksheet…** (⌘P, Ctrl+P) prints the production worksheet,
the pages Export writes as its PDF: on a Mac in the system's print
panel, and on Windows and Linux after a small window has said what's to
be printed and where it goes.

**An AI assistant can draw in it.** In the **Agent** panel you say what you
want, and an assistant you have (Codex, Claude Code or Antigravity) works
on the design in front of you through Broidy's
[MCP server](mcp/README.md), a step at a time, while you watch.
[docs/ai-assistant.md](docs/ai-assistant.md) takes you from nothing
installed to your first request. View › **Ask Agent…** (⌘K, Ctrl+K)
brings the panel with its field ready to write in. **Annotate**, beside
Send, puts comments on the cloth: click to pin one, or drag to mark an
area, and say what should change there. A comment on an object moves
with it, and the comments go with your next message, the assistant told
where each is and what it's on.
Ask it for art in a style ("a sitting cat in flat design", "a kawaii
puppy") and it draws the whole piece for embroidery, by a guide to each of
nine styles: [Art drawn by an AI assistant](docs/drawing-art.md).
It makes flowers as the Flower Generator does, from a style or a preset,
sets them as the Stitch panel does, every setting of it, each change one
undo step, reads back what a flower is set as, and makes one an ordinary
group as Convert to Editable Paths does.

**Extensions add what it doesn't do.** An extension is a small program,
yours or someone else's, that works on the design that's open: from the
**Extensions** menu, or from a button of its own. **Get Extensions** lists
the ones there are to download: one scatters stars over the hoop, another
works out what a design costs to sew, from the price of thread and how
many stitches it has, with the bobbin's thread, for one piece or an order
of them with its fixed costs, and is set as it was left the next time.
Writing one takes a text editor and a quarter of an hour:
[Writing an extension for Broidy](docs/writing-an-extension.md).

![An extension that scatters stars, after it ran on a butterfly; its button is in the bar](docs/images/extension-ran.png)

It speaks nine languages (German, English, Spanish, French, Italian,
Dutch, Polish, Brazilian Portuguese and Turkish), in light and in dark.

## The guides

| | |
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

## The engine

Under the apps is Broidy's embroidery engine, in Rust: shapes in, stitches
and machine files out. It has no window and draws nothing. An app hands it
a design and gets back the stitches to show, check and play, and the file a
machine sews.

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

### What it does

- **Stitches**: running, satin, blanket and manual along a line; fill
  (in four styles, tatami, natural, fur and thread painting: the needle
  points scattered and the rows' ends feathered as far as you set them),
  contour (solid, or open as ripples), appliqué, meander (in twelve
  patterns: classic, loops, waves, hearts, stars, pebbles…), cross-stitch,
  tartan (stripes of your own or a ready-made sett, gingham, buffalo
  check, windowpane, tattersall, pinstripe or awning stripe, woven both
  ways as a check or laid one way as bands) and motif over an area; Flow Run, a shape filled with loose
  strokes as fur, hair, grass, a feather, a sunburst or curls, the
  strokes going at an angle, along guide curves
  drawn on the cloth, out from a point or along the shape's outline;
  sashiko in ten patterns; a library of patterns, each sewn in
  a running stitch (plain, fine, bean, heavy bean or basting), worked
  into a fill as a texture or following the
  shape's outline, and patterns of
  your own, drawn point by point, begun from a shape or an SVG, or
  drawn on the cloth, and kept for every design; a border round
  anything; a photo sewn by its light and dark. Each with its own
  settings.
- **Sewing order**: the whole design planned as it's sewn, with the joins,
  travel, cuts and thread changes between pieces.
- **Lettering**: text set in fonts of shapes (filled or satin) or of single
  lines (run), straight, on an arc or along a path.
- **Machine files**: DST, EXP (with BERNINA's INF), PES, PEC, JEF, VP3
  and PEN, written and opened again as designs; a Coloreel unit's CSE
  opened too, and a ZHS, the file of the machines Zeng Hsing makes (the
  Necchi Logica NCH01AX's), in the threads it lists. One that ends early
  (a download that stopped part way) opens with the stitches it has, and
  says so. A VP3 of several designs opens with all of them, each where
  the file puts it and a group of its own. A VP3, and a PES of version
  5 or later, opens with each thread the spool it names (chart, number
  and name), and a VP3 is written with them; a PES is written as
  version 1, as before.
- **Threads**: the charts of six makers, and the nearest thread to a
  color.
- **Checks**: what's likely to go wrong when it's sewn: a design bigger
  than its hoop, stitches too long or too short, thread piled up, a satin
  too narrow, letters too small.
- **Its file is an SVG**: a design is kept as a drawing any program opens,
  that also holds the whole design.
- **Shapes**: over a hundred ready to draw with, the catalog of more to
  download, and the shapes and lines found in a drawing or a picture.

Everything is in millimetres, from the middle of the hoop.
[engine/ARCHITECTURE.md](engine/ARCHITECTURE.md) says how it's put together.

## What's here

| Folder | What's in it |
|---|---|
| `engine/` | The engine: the `broidy-engine` crate. |
| `desktop/` | Broidy for Mac, Windows and Linux: the app. It runs the MCP server itself, for an agent on the same computer, or an extension, to draw in the designs that are open. How it looks and behaves is set down in [docs/ui-direction.md](docs/ui-direction.md). |
| `mcp/` | `broidy-mcp`, an [MCP](https://modelcontextprotocol.io) server over the engine, for an agent to draw designs with: see [mcp/README.md](mcp/README.md). |
| `extensions/` | The catalog of extensions to download, in the desktop app's **Get Extensions**: programs of one's own, run from its Extensions menu on the design that's showing. See [extensions/README.md](extensions/README.md); [docs/writing-an-extension.md](docs/writing-an-extension.md) says how to write one. |
| `shapes/` | The catalog of shapes the apps download from: see [shapes/README.md](shapes/README.md). |
| `designs/` | The catalog of designs to download, in the desktop app's **Get designs**: see [designs/README.md](designs/README.md). |
| `fonts/` | The lettering fonts, and their licenses. |
| `vendor/` | Other people's code kept as it came: VectorCraft's Image Trace, which the engine finds a picture's outlines with. See [vendor/README.md](vendor/README.md). |
| `docs/` | The guides, and the pictures in them. |
| `tools/` | Making the single-line fonts (`linefont`), keeping the catalogs of shapes (`shapes`), designs (`designs`) and extensions (`extensions`), and the thread charts. |

## Building and testing

With [Rust](https://rustup.rs) installed (1.95 or later):

```sh
cargo run --release -p broidy-desktop   # the desktop app
cargo test --workspace                  # every test
```

On Linux the build needs a few of the system's packages:
[CONTRIBUTING.md](CONTRIBUTING.md#building) lists them.

`bash desktop/package.sh <version>` puts what was built for release into
the file people download, on the system it's run on. The
[Release workflow](.github/workflows/release.yml) does that on the three
systems when a version's tag is pushed, and its first lines say how a
version is released, and what it needs to sign the Mac's app.

Since 0.3.16 the [Audit workflow](.github/workflows/audit.yml) looks up
every crate in `Cargo.lock` in the [RustSec](https://rustsec.org) advisory
database with `cargo audit`: once a week, whenever a push to `main` changes
`Cargo.lock` or a `Cargo.toml`, and when run by hand. It fails on a crate
with a vulnerability; `cargo update -p <crate>` most often moves it on to
the version with the fix.

The pictures on this page and in the guides are taken from the app itself,
by a test: `cargo test -p broidy-desktop --test screens
the_pictures_the_readme_shows -- --ignored` takes them again.

## Contributing

Bugs put right, designs, shapes, extensions and translations are all
welcome: [CONTRIBUTING.md](CONTRIBUTING.md) says how. Found something
wrong, or want something it doesn't do?
[Open an issue](https://github.com/monteirohat/broidy/issues).

## Credits

The engine is Broidy's own code, and stands on other people's work:
machine file layouts and thread charts from open projects, published
stitch methods, and open fonts. A picture's outlines are found by
[VectorCraft](https://github.com/storytold/vectorcraft)'s Image Trace,
whose code is in `vendor/`, under the MIT License. A picture's subject is
found, where the Mac's Vision can't, by
[BiRefNet](https://github.com/ZhengPeng7/BiRefNet) (Zheng Peng and
others, MIT License), its authors' own model file, downloaded when it's
asked for and not shipped with the app, run by
[tract](https://github.com/sonos/tract). The list of machines, eighteen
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
