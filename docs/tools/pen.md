# <img src="images/icons/pen.png" width="32" alt=""> Pen

**Key: P** · its own place in the tools' bar, with
[Curvature](curvature.md) behind it

Places points to draw a line or a shape of exact corners and smooth
curves, as the pen of a drawing program does. An open line is sewn as a
running stitch; one closed round room of its own, as a fill.

![Corners clicked, a smooth point pulled as it's placed, and the first point clicked again to close the shape, which is filled](images/pen.gif)

## How it's used

- **A click** places a corner.
- **Pulled** as it's placed (pressed and dragged), a point is smooth, with
  its two handles.
- **A press on the first point** closes the shape; **on the last**, ends
  the line.
- **Shift** keeps a point to the angles from the one before it (level,
  upright, or half way between), and its handles to the angles from it.
- **Finish** (the capsule at the top of the work area), Enter, Escape, a
  double click or another tool end the line too. Delete, or Ctrl+Z (⌘Z),
  takes back the last point placed.
- **Carried on**: finished, the line stays picked; while it's picked
  alone (an open line, not locked, not lettering) its points show, and a
  press on its last point, or its first, takes it up again: the points
  placed next go on from that end. Finished, it's the same object,
  longer.

## On the cloth

![Four points placed, the smooth one with its handles, and the dashed line from the last to where the next would go](images/pen.png)

- **The stretch to come**: a dashed line from the point placed last to
  the pointer, the stretch a press there would add (straight from a
  corner, curving from a pulled point, and to the first point itself
  where a press would close the line).
- **In line**: the point a press would place is taken into line with the
  points of the other objects and their middles, with the same red lines,
  crosses and "align" tag as the [shape tools](shape-tools.md) show. Not
  with Shift held, nor with Command (Ctrl).
- The pointer is a pen, its tip where the point would go.
- **What a press would do**: where a press does something other than
  place a point, a small mark up and right of the pen's tip says what:
  a ring over the first point (the press closes the shape), a tick over
  the point placed last (it ends the line), and an arrow on from a bar
  over either end of the open line picked (it takes the line up again).
  Held down, the ring and the tick stay till it's let go.
- Corners are white squares, smooth points white circles; the point
  placed last is solid.

## Good to know

- It has no bar under the cloth: a pen's line is sewn with the running
  stitch's stitch length.
- A closed line with room inside is a fill, named for it; its stitch is
  changed in the Stitch panel like any other's.
- Its points are moved afterwards with [Nodes](nodes.md).
