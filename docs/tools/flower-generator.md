# <img src="images/icons/flower-generator.png" width="32" alt=""> Flower Generator

**Key: 2** · behind <img src="images/icons/smart-objects.png" width="20" alt="">
**Smart Objects** (behind [Shapes](shapes.md) in the tools' bar since
0.3.16), under the [Eye Generator](eye-generator.md) in its list · since
0.3.15

Makes a flower, in one of eight styles or eleven presets (three styles
and four presets since 0.4.0), each petal a layer of its own, made to
sew cleanly at its size, from 5 mm to 35 mm and
more. Like the eye, it's a **Smart Object**: it stays a flower, made
again whenever it's set otherwise or resized.

![Smart Objects' list beside its button: the Eye Generator and the Flower Generator](images/smart-objects.png)

![A daisy drawn out as large as the box, then another made at a click](images/flower-generator.gif)

## How it's used

- **Drawn out** from the press to the release, its head is as large as
  the box drawn. **Shift** keeps it as wide as it's high; **Option**
  (Alt) draws it about the press. It's shown sewn while it's drawn.
- **A click** makes one at its usual size, its head's middle there: a
  Daisy, a Cherry Blossom or a Tulip 18 × 18 mm, a Wildflower 12, a
  Forget-me-not 10, a Sunflower or a Rose 30, a Peony 32, or the preset's
  own size.
- Let go, it's a new group of the flower's parts, each petal an object of
  its own: Leaf 1, Leaf 2…, Stem, Petal 1, Petal 2…, Center, Border,
  sewn in that order, the group named "Flower 1", "Flower 2"…, all of it
  picked. Since 0.4.0, where it has them, Veins 1, Veins 2… over the
  leaves after the stem, Inner Petal 1… and Innermost Petal 1… for its
  inner rings, Fibers over the petals, and Center Detail (its seeds,
  stamens or texture) with the center. A flower comes with no stem: its
  stem and leaves are switched on in the Stitch panel. One change; the
  tool stays in hand.

## The bar under the cloth

![The Flower Generator's bar: its eight styles, each drawn, and Preset](images/flower-generator-bar.png)

- **The styles**, each a tile with the flower drawn as it will be sewn:
  **Daisy** (a dozen white petals round a yellow center; to begin with),
  **Wildflower** (six pointed petals as lines, in lavender),
  **Forget-me-not** (five round blue petals, a yellow center), **Cherry
  Blossom** (five pink petals notched at their tips), **Sunflower**
  (eighteen pointed yellow petals round a large brown center with its
  border), and since 0.4.0 **Rose** (thirteen round petals curled round
  each other in a spiral, round a spiral center), **Peony** (two rings of
  eight broad waved petals round stamens) and **Tulip** (a cup of three
  pointed petals seen from the side, the front one over the two behind).
- **Preset**: a button with the flower it makes drawn in it. Pressed, it
  shows them all drawn: None, and Tiny Baby Flower (6 mm), Classic Daisy
  (20), Delicate Wildflower (12), Chamomile (15), Forget-me-not (10),
  Cherry Blossom (18), Sunflower (35), and since 0.4.0 Botanical Cosmos
  (25, eight round pink petals in Flow Run strokes round a textured
  center), Soft Poppy (28 × 26, four broad waved coral petals round a
  dark center), Garden Rose (30, a rose in deep pink) and Minimalist
  Tulip (15 × 22, a tulip as lines). A preset chosen lights its style; a
  style pressed is that style with no preset.
- Under it, the size a click makes: "Drag out a flower, or click for one
  of 18 × 18 mm."

![The presets, each drawn as it's sewn](images/flower-generator-presets.png)

## In the Stitch panel

A flower picked is set in the Stitch panel, in sections that fold:
General (style, preset, width, height, rotation, flips), Petals (count,
shape: Round, Oval, Pointed or Notched, length, width, root width,
notch), Center (its size, and since 0.3.16 its Offset X and Offset Y off
the head's middle), Border, Stem (its curve and taper), Leaves, Appearance
(how each part is sewn: Auto, Outline, Satin or Fill, a fill's rows
along or across, and its threads, or one of five palettes: Soft Nursery,
Classic Wildflower, Lavender Garden, Vintage Botanical, Minimalist
Neutral), Optimization (detail, cutting back what's hidden, overlap) and
Variation (a seed that varies the petals). What's left out or simplified
at its size is said there. **Convert to Editable Paths** leaves the
flower as its parts, an ordinary group.

Since 0.4.0:

- **Petals**: **Arrangement**, Radial, Spiral or Cup. Radial petals
  stand round the middle in 1 to 3 **Rings**, each inner ring reaching
  as far out as **Ring reach** says, turned by **Stagger** from the ring
  round it and sewn over it, in its own thread (**Inner rings**) if you
  like. Spiral curls them round each other, as a rose's; Cup stands 2 to
  5 of them in a cup seen from the side, as a tulip's, with no center.
  **Curvature** bends each petal to one side, **Wave** makes its edges
  wavy and **Scallop** lobes them (not in a spiral).
- **One Petal**: pick a petal from the list (Petal 1, Inner Petal 2…) and
  it's outlined on the cloth; set its own **Length**, **Width**,
  **Rotation**, **Shape** and **Color**. The flower stays a flower: the
  petal keeps what's set when the flower is moved, resized or set
  otherwise, and where it isn't made (fewer petals, too small) the panel
  says so and keeps it for when it is. **Reset Petal** makes it like the
  rest again; choosing a style or a preset does that for every petal.
- **Center**: its **Style**, Solid, Seeds, Stamens, Textured or Spiral,
  how many seeds or stamens (Auto, as many as suit it) or how many
  **Turns**, and the thread they're sewn in.
- **Fibers**, a section with its switch: Flow Run strokes out from the
  petals' roots, shading them, with their length and thread.
- **Stem**: its **Angle**. **Leaves**: how they stand (Alternate,
  Opposite, Random), their **Angle**, where they **Start** and how far
  they **Spread** down the stem, and **Veins** with their **Branches**
  and thread.
- **Appearance**: **Texture** sews each petal in Flow Run strokes, the
  cloth showing between them.

<img src="images/flower-generator-panel.png" width="300" alt="A flower picked, set in the Stitch panel">

<img src="images/flower-generator-center.png" width="300" alt="The Center section: its thread, its size, Offset X and Offset Y, the center dragged off the head's middle by its sight, and its Style">

## Its handles on the cloth

Since 0.3.16, a flower picked with **Select**, all of it and nothing
else, has small handles on the cloth, once its head is about 36 points
across on the screen. Each sets one thing:

- **Head size**, a square on the head's edge, up and right: dragged out
  or in, the head is larger or smaller about its middle.
- **Petal length**, a diamond where the top petal begins: in toward the
  middle, longer petals; out, shorter. (A petal reaches the head's edge,
  so it's where it begins that moves.)
- **Center size**, a diamond on the center's edge, under its middle, and
  **Center position**, a sight in its middle that goes anywhere within
  half the head's half width and height (with a center).
- **Stem length**, a diamond at the stem's foot, and **Stem curve**, a
  diamond half way down it, going across it (with a stem).

Over one, the pointer says which way it goes and a capsule what it
sets. Dragged, the flower is made again as it goes, that handle alone
showing with the line it goes along dashed, the capsule saying what
it's set to ("Head size · 30 × 30 mm") and the Stitch panel following;
it stops where the panel's slider would. Let go, it's one change to
undo, and it's a flower still. Of handles too near to tell apart, the
ones further out show, the center's as you zoom in. A press anywhere
else on the flower moves it, as before.

![A daisy with a stem picked whole, its handles on the cloth; the head's handle dragged out, the capsule saying the head's size as it grows](images/flower-generator-handles.gif)

## It's a smart object

- **Made again to suit its size**: moved, turned or resized as a whole,
  it's made again there. Petals too many for the room are fewer, a notch
  too small to show isn't cut; under 8 mm across a flower has the least
  detail (a rose, or a flower with rings, under 20 mm since 0.4.0); a
  center under a millimetre isn't sewn, and one under 1.5 mm is a star
  of stitches across it, twice round, so it holds.
- **Sewn to sew cleanly**: what's under a part is cut back to the
  overlap under it; a petal is a satin from its root to its tip where
  it's up to 6 mm wide, a fill where it's wider; each petal begins and
  ends at its root, so the thread runs on from petal to petal under the
  center with no cut, and from leaf to leaf along the stem.
  Since 0.4.1: a satin petal begins straight across its foot, where it
  comes out from under the center, so a large flower hasn't too much
  thread there; a petal notched at its tip is a fill where it's wide
  enough for one and else a satin across it, so a small Cherry Blossom
  shows its notch and isn't too dense; the pocket of cloth between two
  petals' feet and the center is filled; and in Outline a petal's line
  that's a length of thread by itself has the four stitches it needs
  to hold.
- **One of its parts changed by itself** makes it an ordinary group of
  its parts as they are.
- **Picked whole** (since 0.3.16), it shows its frame and its handles,
  and none of its parts' own dashed lines or corner balls, so nothing on
  the cloth sets one part by itself, as an eye picked whole.
- Copied and pasted, it's a flower still.
- A sampler of every style at 5, 8, 12, 18, 25 and 35 mm, to sew on a
  machine, is in
  [`docs/samples/flower-sampler.svg`](../samples/flower-sampler.svg), and
  the rose, the peony and the tulip at the same sizes (since 0.4.0) in
  [`docs/samples/flower-sampler-more.svg`](../samples/flower-sampler-more.svg).
