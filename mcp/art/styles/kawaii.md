# Kawaii

The Japanese cute: a small character with a huge head and a pose, a soft dark-brown outline round every part, big dark eyes with a highlight, pink blush, and often an accessory of its own. Even a flower has a face and arms.

## What makes it kawaii

These hold for every drawing in the style, whatever it shows and whatever it's drawn from:

- **A big head and a small body**, everything round: no long limbs, no sharp corners.
- **A soft outline of one weight** round the figure and wherever one part lies over another, in dark brown, never black.
- **A sweet face**: dark eyes with a highlight, set wide and low; a tiny nose and mouth; pink blush on the cheeks.
- **Soft colors**: one body color, cream, pink, the outline's dark and white; five or six threads.
- **Alive**: a pose, a tilt of the head.

## With a picture to go by

The picture decides what's drawn: see "When a picture is given" above. A picture that's kawaii already is drawn as it is: its pose, its face, its accessory or none. A picture in another manner (a photo of a pet, a plain drawing) keeps its subject, its pose, its markings and its colors, and is given what makes it kawaii: the proportions, the outline, the face. From this guide take "What makes it kawaii" and "Stitches"; the character's own measures below are for when the picture doesn't say.

## A character from words alone

Asked for a subject in words and nothing else ("a puppy"), draw this character. Its sizes are for a design about 80 mm on its longest side; scale them with the design. Where the words say otherwise (a pose, a part, a color), the words decide.

- **A character with a pose, not a ball.** It lies, sits, waves, leans: a paw raised to the chin, a tail curled up, a leaf held out like an arm. Three-quarter or front view; the head tilted 5 to 8° to one side.
- **Head half the figure.** The head about 50 mm wide and about half the height; the body small under or beside it (a body 30 to 40 mm), limbs short and round (paws ovals of about 15 × 10 mm, arms and tails sausages 8 to 10 mm thick).
- **An outline of one weight round everything,** 1.3 mm, dark brown (`#4a3333`), never black: the silhouette, and inside it a line wherever one part lies over another (chin over body, paw over body, bow over head). Only those lines: no fur strokes, no whiskers, no fingers.
- **A face mask.** On an animal, the lower half of the face in cream: two round lobes side by side (each about 30 mm across) that meet in a "V" dip between the eyes, reaching the head's edge at the cheeks and chin. A tail tip or chest in the same cream.
- **Eyes big, wide apart and low:** upright dark ovals of 6.5 to 7 mm × 8 to 8.5 mm, their centres 22 to 24 mm apart, on or just below the head's middle line, inside the mask. One round white highlight of 2.8 mm in each, up and to the same side.
- **Nose and mouth tiny, between the eyes and below them:** a nose of about 4.8 × 3.3 mm (an oval in the outline's dark, or a rounded triangle in pink); right under it a "w" mouth about 8 mm wide and 2.5 mm deep.
- **Blush:** a pink oval of about 8 × 5.5 mm under each eye, towards the cheek; it may run under the outline at the cheek.
- **Ears with character:** droopy ears in a darker shade of the body, or pointed ears with a pink inner shape (at least 6 mm across, inside the ear, not touching its edge).
- **One accessory,** big enough to read (15 to 25 mm): a bow by an ear (two lobes and a round knot), a scarf, a pot with a heart. In a color the palette already has.
- A thing with no face of its own gets one: a flower's centre is a face disc (about 28 mm) with the same eyes, mouth and blush, and no nose.

## Palette

Narrow: one body color, cream, pink, the outline's dark, and white for the highlights; at most one more (a darker body shade for ears, a green for leaves). 5 or 6 threads.

- Body: `#e2b27e` (tan), `#c3bfd6` (lilac grey), `#ffe08a` (butter). Darker shade for ears: `#b07f55`.
- Cream `#fbe9d2`; pink `#f29bab` (blush, inner ear, bow, nose, petals); green `#8fcf9c`.
- Outline, eyes, mouth `#4a3333`; highlights `#ffffff`.

The cream mask against the body, and the pink against both, differ clearly; the dark outline separates the rest.

## Stitches

Order: body color, cream, darker shade, pink, dark, white. Each thread once, so `thread_changes` is the colors less one.

- **Base:** one fill of the body color with the whole silhouette as its path (head, body, limbs, ears, tail and accessory together, as one closed shape). Everything else lies on it, so no cloth shows between parts.
- **Colored parts** (mask, ears, inner ears, bow, scarf, blush) as fills over the base, each one path, cut to the part it belongs to. A part's edge under an inner line goes 0.5 mm past the line's middle.
- **Row angles are chosen, not left:** the mask's rows upright (90°, plus the head's tilt), so its lobes get a clean edge. The base's angle is the one that gives the fewest trims: try every 15° and read `trims` from `check_design`; the difference is up to 5 trims. A small pointed shape (a heart) has its rows along its point.
- **A colored part must not cut the base in two.** A fill laid across a limb or an ear from edge to edge leaves the base's far side as an island: one more trim each. Put the bow or scarf where it touches the silhouette on one side.
- **Lines, in the dark thread, in this order:**
  1. The inner lines first, satin 1.3 mm, each ending 0.4 mm short of the line it meets.
  2. Between one inner line and the next, a running stitch (stroke 0.3 mm, `run`) along the silhouette's path, from where one ended to where the next begins: the outline covers it. A line that ends inside the figure (on another line) is walked first, from the silhouette inwards, then sewn as satin back out over its own walk. A closed loop (a face disc, a bow's knot) is sewn at the inner end of such a line.
  3. The silhouette last: one closed satin 1.3 mm, the same path as the base fill, beginning where the last inner line ended.
  
  Sewn so, all the lines and the outline are one run of thread without a trim.
- **Eyes** after the outline, as fills in the same dark. **Nose** as a fill (2.5 mm at its narrowest).
- **Mouth:** one path, satin 1.2 mm: two bowls with a rounded peak between them (the peak's two sides at least 2 mm apart, so they don't sew onto each other). One path, so no trim inside it.
- **Highlights last,** white fills of 2.8 mm (never under 2.5).
- A fill with an outline is at least 4 mm across; a stem or limb at least 5 mm.

## Trims

What's left are the separate pieces of one thread: two blushes, two eyes, the mouth, the second highlight, a tail tip, a bow. Expect 8 to 12 for a character of 25 to 35 pieces. More than 12: look for inner lines sewn without their walks, a base cut into islands, or a base angle not tried.

## Avoid

In any drawing: black outlines; an outline of uneven weight; eyes under 5 mm or without a highlight; fur strokes and fingers; more than 6 threads; an accessory so small it's all outline (a bow under 15 mm); two lines running side by side less than 2.5 mm apart (move the part out past the edge, or well inside).

In the character from words alone, besides: a ball with a small face; a symmetric, stiff front view with no pose; whiskers.

## Checklist

- With a picture: the subject is the one in the picture, in its pose, with its markings and colors.
- From words alone: head about half the height, tilted; a pose you can name; mask in two lobes; one accessory, 15 mm or more.
- Eyes 6.5 mm or more, wide and low, each with a highlight; blush under each eye; tiny nose and "w".
- The base one path; the outline that same path, sewn after the inner lines and their walks.
- `trims` at most 12; `thread_changes` the colors less one; no warning in `check_design`.
- In the preview, zoomed on the face: the mask's edge clean, the highlights whole, the mouth a soft "w" with no spike.
