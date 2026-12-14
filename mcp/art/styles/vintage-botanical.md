# Vintage Botanical

A spray of wild flowers as hand embroidery drew them a hundred years ago: the flowers only outlined, the cloth showing through as their color, long blade leaves sewn half in slanting satin and half left open, everything growing from one point. Here the stitches are the style: there are no filled areas at all, only satin columns and running lines.

Sizes are for a design about 80 mm on its longer side.

## Look

- **Lots of cloth.** Far more cloth than thread inside the design's box. An airy, asymmetric fan (or a sprig, or an open wreath): never a filled mass, never mirrored left to right.
- **One foot.** Every stem and blade grows from a single point (a spray, a sprig) or from where two branches meet (a wreath). Nothing floats.
- **Flowers are outlines.** A petal is a dotted outline in pale gold with nothing inside but the cloth and three fine lines fanning from the centre. A flower seen from the front has five petals of slightly different sizes round a small solid rust centre; one seen from the side is three lobes on a fan of green lines (its cup).
- **Blade leaves.** Long, pointed at both ends, gently curved, widest near the middle. One half of each is satin slanting towards the tip; the other half is cloth, with one running line for its edge.
- **Small things.** A bud is a gold drop on a stem's end with two fine green lines beside it. A leaflet is a small green drop on the stem. Berries are small rust rounds in twos and threes on a fine stalk.
- 2 to 3 flowers, 3 to 5 blades in a spray; 7 to 11 leaves on a sprig or wreath. Odd numbers, unequal sizes, one element clearly the tallest.

## Palette

Three threads, sewn in this order, and a cream or natural linen (`#f4f0e6`) under them:

| thread | color | sews |
| --- | --- | --- |
| olive green | `#868a4a` | blades, leaves, stems, stalks, cups |
| pale gold | `#d2ae45` | petal outlines, their inner lines, buds |
| rust | `#a5553a` | flower centres, berries |

Muted and warm, none bright. The gold is the lightest: on a white cloth take it a step darker (`#c29a32`) so the outline still reads. No black, no white, no fourth thread.

## Stitches

Each element, how to draw it, and the words its id carries. Draw the three threads as three groups in the SVG, green first, then gold, then rust.

**Blade or leaf** (green). Two objects, both starting at the leaf's foot:

1. its open half's edge: a line, stroke 0.5, from the foot round the outside to the tip, id `edge run r=2 l=2` (sewn out and back: the thread is at the foot again);
2. its satin half: a closed shape between the other edge and the leaf's middle line, both ends pointed, id `blade satin ul=center lean=40 join=run`. `satin` on a closed shape sews a column whose width follows the shape (a stroke can't taper). `lean` slants the stitches: 38 to 42, with the sign that sends each stitch's outer end towards the tip (it changes with the side the satin half is on: look at the preview). `ul=center` makes it sew up the middle and come back, ending at the foot.

A blade from the foot: 45 to 75 mm long, 5 to 6.2 mm wide in all (its satin half 2.5 to 3.1 mm). A leaf on a stem: 8.5 to 20 mm long, 3.8 to 6.6 mm wide. Keep a blade to 6.5 mm in all: the look is a narrow ribbon of satin, and its slanted stitches are already 4.4 mm long (the engine splits a satin stitch at 7 mm).

**Stem** (green). Two objects on the same curve:

1. a walk up it: a line, stroke 0.5, id `under run l=2.5`, from the foot to the top, cut into pieces that stop at every place a leaf, stalk or side stem grows (a piece under 5 mm takes `l=` half its length);
2. the stem itself: the same curve drawn from the top back to the foot, stroke 1.2, id `stem satin` (a side stem: `stem satin join=run`). It covers the walk.

Between the walk's pieces come the things that grow there, each one returning to its place on the stem. So the order in the file is: walk, leaf, walk, stalk, walk, top, stem satin.

**Flower seen from the front** (gold, then its centre in rust). Radius R of 8 to 11 mm (16 to 26 mm across), in this order:

1. inner lines: one line, stroke 0.5, id `rays run l=2.2`. It starts on a small ring round the centre (radius 0.11 R: the rust centre will cover it), goes out along a ray and back, steps along the ring to the next, and ends where it began. Three rays a petal, the middle one 0.74 R long, the side ones 0.58 R, 0.2 of a petal's angle apart;
2. the petals: one line, stroke 0.5, id `petals run bean=3 l=1.2`, beginning at the very point the rays ended: out to the notch between two petals, then round all five. `bean=3` sews each stitch three times: the bold dotted outline of the old pieces. Notches at 0.5 R, petal tips at about R, each petal 85 to 115% of the others;
3. the centre: a round 3.2 to 4.4 mm across (0.4 R), id `centre satin`, in the rust group.

**Flower seen from the side** (gold, on a green cup). The cup: 5 lines fanning 76° from the stem's end, 5 to 6 mm long, as one line out and back along each, id `calyx run l=2.5`. The flower, 11 to 13 mm: its inner lines `rays run l=2.2` (three, out and back from the cup's mouth), then its three lobes as one line `petals run bean=3 l=1.2`.

**Bud** (gold): a drop 6 to 7.5 mm long, 2.8 to 3.4 mm wide, closed shape, id `bud satin ul=center lean=10`. Beside it in green, two curved lines out and back from the stem's end, id `sepals run l=1.8`.

**Leaflet** (green): a drop 5.5 to 7 mm long, 2.3 to 2.8 mm wide, id `leaflet satin ul=center lean=10 join=run`.

**Berries** (rust) on a stalk (green). The stalk: a line 5 to 8 mm, stroke 0.5, id `stalk run r=2 l=1.5`. Each berry a round 3.6 to 3.8 mm across, the berries of a bunch just apart (centres 4 mm), ids `berry satin join=run` for all but the bunch's last, which is `berry satin`.

What keeps the thread whole:

- A hop of 1 mm or less is sewn across, not cut. Anything longer is a cut. So every object begins where the one before ended.
- `join=run` on an object carries the thread on to the next one sewn: it closes the last millimetre between a leaf's satin and its stem, between a side stem and the stem it grows from, and between the berries of a bunch.
- The whole green is one unbroken run of thread. The only cuts are between one flower, bud or bunch and the next.

Rules of place:

- Nothing passes behind a flower. A petal is only an outline: a leaf or stem behind it would show inside it. Keep 2 mm of cloth between a flower's outline and anything else; a stem ends on a petal's tip.
- Blades and stems cross only in the last 10 mm above the foot. Set the feet of the outer blades 0.8 mm to either side of the foot point (still within a hop), so three satins don't pile on one spot.
- Two satins side by side: 2 mm of cloth between them once they've left the foot.
- A running line's pieces 2 mm or longer; a ray no shorter than 4.5 mm.

## Avoid

Fills of any kind (a filled petal or leaf is another style). A leaf that is satin on both halves throughout the piece: at most one or two small leaflets. Closed, symmetric, dense arrangements. Flowers over leaves. More than three threads. Bright or saturated color. Outlines round the satin. Stems thicker than 1.5 mm. Many separate berries or buds: each bunch is a cut.

## Checklist

- No fill in the design: `get_design` lists only `run` and `satin`.
- `thread_changes` is 2.
- `trims` is the flowers, buds and bunches less two (one cut between each and the next of its thread): 3 to 6. More means the green is broken: find the object that doesn't begin where the last one ended.
- Stitches: 1,500 to 3,200.
- No issues. A `short_run` on a stalk: shorten its stitch (`l=1.5`).
- Zoomed preview of a flower: the rays' ring hidden under the centre, the outline closed, no stray line between rays and petals.
- Zoomed preview of a leaf: the satin slants towards the tip, the edge line meets it at both ends.
- Whole preview on `#f4f0e6`: more cloth than thread, one clear tallest element, nothing touching a flower but its stem.

## What Broidy can't do yet

Found while making the three samples (`flor`, `ramo`, `coroa`); none is faked in them.

- **A petal can't hide what lies behind it.** In the old pieces a flower may sit over a leaf. Here the leaf would show through the outline, so flowers stay on bare cloth. It would take a way to cut one object's stitches out of another's shape without sewing a fill.
- **A satin ends square.** Buds, leaflets and berries are blunter than hand-sewn ones, which close to a point with shorter and shorter stitches.
- **The thread's way is laid by hand.** The engine doesn't walk under a satin still to be sewn to reach the next object: every walk (`under`), every out-and-back line and every `join=run` above is drawn or said. A leaf's satin narrower than about 2 mm gets no underlay unless `ul=center` is said, and then it ends at its tip, not its foot, and the thread is cut.
- **`check_design` counts the cuts but doesn't say where they are.** Finding a broken chain meant reading each object's first and last stitch.
- **Carried thread between berries lies on top** of the berry just sewn (one stitch of the same color, hardly seen), not under it.
- **A tight curve in `bean` stitch is a little angular** at `l=1.2` (true to the dotted outline, but a hand would round it).
- **The preview has no sheen**, so the satin's slant, which is half the look in the photo, reads less on screen than it will in thread.
