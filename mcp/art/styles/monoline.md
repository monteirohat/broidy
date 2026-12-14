# Monoline

The whole drawing is one line weight: a single continuous-looking line, like a drawing done with one pen. No fills.

## Look

- One stroke width for every line, round joins.
- As few lines as tell the subject: a dog is its outline, an ear, an eye, a nose; a flower its petals' outlines and a stem.
- Lines flow: long smooth curves, few separate pieces, ends tucked against other lines.
- Open lines are fine (an outline that doesn't close where it doesn't need to).
- Eyes and nose: a solid dot 3 to 3.5 mm is the one fill allowed, or a short line.

## Palette

1 color, at most 2 (a second for one accent: a collar, a flower's centre). A dark that stands out on any cloth: `#2b2b2b`, `#1f3a5f`, `#7a2e2e`.

## Stitches

Choose one weight for the whole piece:

- **Bold** (the usual): stroke 1.5 mm, sewn as satin. At least 2 mm of cloth between two lines' edges: 3.5 mm centre to centre.
- **Fine**: stroke 0.5 mm with `run r=3` in each line's id, a running line sewn three times over. Lines at least 1.5 mm apart.

- Corners rounded, radius at least the line's width; a satin turning a sharp corner bunches.
- Where a line turns back on itself (between two petals, the tip of an ear or a leaf) it's a U at least 1.75 mm across at its centre line, never a hairpin.
- Satin ends are square: a line that ends on another line stops on that line's centre, about 0.5 mm short of it.
- The accent color last, after the dots: one thread change in all.

## Avoid

Fills (but the dots), two line weights, hatching, short fiddly strokes, many separate pieces.

## Checklist

- One line weight throughout; recognisable from the line alone.
- `trims` at most 6 (whiskers count: two a side, or a pair as one V-shaped path).
- `thread_changes` 0 or 1.
- Zoomed preview: no two lines merged, no spike at a turn.
