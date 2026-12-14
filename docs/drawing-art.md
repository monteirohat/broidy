# Art drawn by an AI assistant

Ask Broidy's assistant for a piece of art in a style ("a sitting cat in
flat design", "a kawaii puppy with a scarf") and it draws the whole thing
for embroidery: shapes sized so that they sew, layered in the order
they're sewn, in a handful of threads. It then checks its own work, looks
at the stitches, and puts right what would sew badly before it tells you
it's done.

![A sitting grey cat in flat design, as the thread it's sewn in: the stitches of a drawing the assistant made from one sentence](images/art-flat-cat.png)

*"A sitting cat, in flat design": 64 × 80 mm, 9,002 stitches, five
threads, nothing left to put right.*

This is new after version 0.3.7. In an earlier Broidy the assistant draws
shape by shape and has no guides to the styles.

## What you need

An assistant set up in the **Agent** panel.
[An AI assistant in Broidy](ai-assistant.md) takes you through that: it's
a download and a sign-in, once.

## Asking

Open a design (a new one will do), set its hoop, and write what you want
in the Agent panel:

- "A sitting cat, in flat design."
- "A kawaii puppy waving, with a red scarf, 70 mm tall."
- "A fern in monoline, 60 mm, in dark green."
- "A spray of wild flowers, vintage botanical, in olive, gold and rust."

Write in your own language; the styles' names are understood in it too.
Say the subject and the style. Everything else is optional, and worth
saying when you care about it:

| You can say | Otherwise |
|---|---|
| the size ("60 mm tall") | 80 mm on its longest side |
| the pose, and what it holds or wears | the assistant chooses |
| the colors, or how many | the style's usual palette |
| where it goes ("in the top left corner") | the middle of the hoop |

No style in mind? Ask "which art styles are there?" and it lists them.

## From a picture

Attach a picture with the **+** under the field and say what you want of
it: "make these four animals from the picture, in flat design". The
picture is laid on your design as a reference image, and the assistant
draws *that picture*, made to sew:

- the same subjects, as many, each in its own pose and proportions;
- the parts the picture has (the line of a leg, whiskers) and none it
  doesn't have;
- the same colors, as threads.

It measures the picture, draws over it, and compares its stitches with
the picture before it's done. What it changes, it changes so that the
piece sews (a part too small made bigger, two near-alike colors made one
thread), and it tells you what and why at the end. The style you name
changes only what the picture doesn't already have of it: an outline
taken off, shading made flat.

In our trial, a picture of four flat animals came back as the same four,
in place, in 32,000 stitches, nine threads and 26 cuts, with nothing for
the check to find, in nine minutes.

For the picture *exactly* as it is (a logo), there's `/trace` instead:
Broidy makes the shapes from the picture's own dots. The outlines are
less clean than drawn ones, and worth a look close up.

Hide or remove the reference image when you're done; it's never sewn.

## The styles

| Style | What it looks like | How it sews |
|---|---|---|
| **Flat Design** | Solid shapes of flat color with no outline and no shading: simple rounded forms, about three tones a subject. Asked for in words alone, a character with a big head and a sweet face on a light mask. | Mostly fills. Around 9,000 stitches and 20 cuts at 80 mm. |
| **Monoline** | The whole drawing in one line weight, as if done with one pen. No fills. | The lightest and quickest: one or two threads, a couple of thousand stitches. |
| **Silhouette** | The subject as one solid shape in one color, known by its outline; detail is cut out of it and shows the cloth. | One thread and one or two cuts: the easiest to sew. |
| **Minimalist** | The fewest elements that still say the subject, with a lot of cloth showing. | Small and quick: few stitches, few cuts. |
| **Cute Cartoon** | A soft, friendly character of a few flat shapes with no outline: chunky rounded forms, small dot eyes, a tiny smile, muted warm colors. | Fills in a few threads; ten cuts or fewer. |
| **Kawaii** | The Japanese cute: a huge head and a pose, a soft dark-brown outline, big eyes with a highlight, pink blush and often an accessory. Even a flower has a face. | The heaviest of the characters: around 13,000 stitches at 80 mm, in five or so threads. |
| **Geometric** | The subject built from triangles, circles, arcs and straight edges, faceted in two or three tones. | Many small fills at different angles, which catch the light apart; more cuts. |
| **Paper Cut** | Layers of cut paper stacked on each other, each with a slight shadow under its edge. | The most thread of all: each layer has its shadow in a darker thread under it. Up to 14,000 stitches and nine thread changes. |
| **Vintage Botanical** | Plants only. A spray of wild flowers as hand embroidery drew them: the flowers outlined, long leaves half in slanting satin, all growing from one point. | Satin and running stitch, no fills: three threads and a few cuts. |

The figures come from our own trials at 80 mm and are there to compare
the styles by; your design's are in what the assistant tells you at the
end.

## What happens while it works

1. It reads the guide to the style (and looks at your picture, if you
   gave one) and plans the drawing: the parts, back to front, their sizes
   and their threads.
2. The drawing appears on the cloth all at once, as one group named after
   the subject in the **Layers** panel.
3. It runs Broidy's check, and looks at the stitches, whole and close up
   on the face and wherever parts meet.
4. If something is wrong (a part too small to sew, cloth showing between
   two fills, a face that doesn't read) it takes the drawing off and puts
   a corrected one in its place. You see this happen, up to five times.
5. It tells you what it made: the size, the threads, the stitch count, the
   cuts and thread changes, and anything it couldn't put right.

A piece of art is a long request: the cat above took ten minutes. The
assistant stops by itself after fifteen. It also uses more of your
account's allowance with the assistant's maker than a small change does.

## Afterwards

- **One Undo takes the whole drawing away**, however many times the
  assistant redrew it. (Where it went on to adjust single objects, each
  of those is an Undo of its own first.)
- **Ask for changes in the same chat**: "make the tail longer", "the eyes
  further apart", "the scarf in blue". Small changes are made to the
  objects that are there; a change to the drawing itself has it drawn
  again.
- **It's a group of ordinary objects.** Move it, resize it, change a
  thread or a stitch as you would anything you drew yourself. Mind that
  shrinking it shrinks its smallest parts too: for a much smaller piece,
  ask for it at that size instead.
- **Your own threads**: "match the colors to Madeira" (or your maker's
  chart) sets each to its nearest spool.
- **Play it in the Player, and sew a test** before you trust it with good
  cloth. The check finds what it can measure; only the machine shows how
  an outline's weight or a fill's pull looks in thread.

## Getting better results

- **One subject a request.** A dog and a cat are two requests, each its
  own group.
- **Say what makes it yours**: the pose, the breed, what it holds. "A
  dog" gets the plainest dog.
- **Pick the style for the size.** The guides are written for about
  80 mm, and nothing is drawn under 40 mm. Smaller pieces suit the plain
  styles (Silhouette, Monoline, Minimalist); a Kawaii face has many small
  parts and needs the room.
- **A stronger model and a higher effort** (the bar under the panel's
  field) can draw better, and take longer.
- **A face that isn't right** is quicker to fix by saying what's wrong
  ("the mouth is too low") than by asking for the whole thing again.

## What it won't do

- **Characters, logos and other artists' work.** It draws original art
  only, and will offer an original design in the style instead.
- **Photographs and shading.** These are styles of flat color and line.
  For a picture sewn from its light and dark there's `/photo`, and
  `/trace` makes a picture into shapes.
- **Vintage Botanical animals.** That style is for plants.
- **Lettering inside the drawing.** Ask for the words separately: they're
  set in Broidy's fonts, which sew.

## With an agent of your own

The guides and the tool that puts a drawing in are part of Broidy's
[MCP server](../mcp/README.md), so any agent connected to it has them,
inside the app or outside it (Claude Code, Claude Desktop and others, with
`broidy-mcp` and designs kept as SVG files):

| Tool | What it's for |
|---|---|
| `list_art_styles` | the styles there are, each with what it looks like |
| `get_art_style` | a style's guide, with the rules every drawing follows before it |
| `add_drawing` | a whole drawing put in the design in one step, written as an SVG in millimetres |

An agent is told of them when it connects. Asked for art in a style, it
reads the guide, writes one SVG, calls `add_drawing`, then `check_design`
and `preview`, and takes the drawing back with `undo` to put a corrected
one in.

## Drawing it yourself

The guides aren't only for an assistant. They're plain text in the
repository, and what they say holds for any SVG you draw for Broidy in a
drawing program and open or paste in:

- [Drawing art for embroidery](../mcp/art/drawing.md): how Broidy reads
  an SVG, the smallest sizes that sew, how fills meet, lines, cuts and
  thread changes, colors, and the words in a shape's name that say how
  it's sewn (`body fill a=45`, `smile run r=2 l=1.3`).
- The styles:
  [Flat Design](../mcp/art/styles/flat-design.md),
  [Monoline](../mcp/art/styles/monoline.md),
  [Silhouette](../mcp/art/styles/silhouette.md),
  [Minimalist](../mcp/art/styles/minimalist.md),
  [Cute Cartoon](../mcp/art/styles/cute-cartoon.md),
  [Kawaii](../mcp/art/styles/kawaii.md),
  [Geometric](../mcp/art/styles/geometric.md),
  [Paper Cut](../mcp/art/styles/paper-cut.md),
  [Vintage Botanical](../mcp/art/styles/vintage-botanical.md).
