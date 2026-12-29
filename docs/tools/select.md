# <img src="images/icons/select.png" width="32" alt=""> Select

**Key: V** · the first place in the tools' bar

The arrow. It picks what's on the cloth, moves it, resizes it and turns
it, and with something picked a bar under the cloth has what's done to
it.

![A heart is clicked and picked, dragged level with the star (a red line says they're in line), made larger by a corner of its frame and turned by the knob over it](images/select.gif)

## How it's used

- **A click** on thread picks the object it belongs to (the one on top),
  with all it's grouped with. With no thread there, it picks the
  reference picture under it, if there is one that isn't locked or
  hidden.
- **Dragged**, what's picked moves. As it comes near another object it's
  taken into line with it: its left, middle or right, or its top, middle
  or bottom, to the other's, and a thin red line shows where they meet.
  Hold **Command** (Ctrl on Windows and Linux) to move it freely.
- **A press on nothing** lets go of what's picked; dragged from there it
  draws a band, and the objects it reaches are picked.
- **Shift** keeps what's picked: a click adds an object, or lets one go
  that was picked, and a band picks what it reaches besides.
- **The frame** round what's picked has handles: a corner resizes it
  whole, the middle of a side stretches it one way, and the knob over it
  turns it. Resized, it's lined up with the other objects too.
- **The arrow keys** move what's picked a tenth of a millimetre, a whole
  millimetre with Shift, and on while the key is held.
- **Two clicks on lettering** type its words again where they are, as the
  Type tool does: Enter starts a new line of them (since 0.4.1; before,
  it kept them, as it still does those along a line); **Ctrl+Enter**
  (**⌘Enter** on a Mac), or a click elsewhere, keeps them; Escape leaves
  them as they were.
- **Two clicks on any other object** show its needle points, to be moved
  one at a time (since 0.3.15) or several together, picked with Shift or
  a band and dragged or moved with the arrow keys (since 0.3.16).
- **Delete** (or Backspace) takes out what's picked; **Escape** lets go
  of it. Where a join of a satin is picked (a click on its line or an
  end), Delete takes away that join instead, and the object stays (since
  0.3.16); Escape lets go of the join first.

## The bar under the cloth

With something picked, the selection's bar shows under the cloth. From
the left:

- **Round Corners** takes the corners off the outlines picked: Round,
  Inverted or Chamfer, as far back as its slider says, seen as it's set.
  To take off some corners alone, pick their nodes with
  [Nodes](nodes.md), whose bar has it too.
- **Sides and Points** (since 0.3.15) sets how many sides a polygon has,
  and how many points a star has and how far in its notches are, after
  they're drawn. Its **Polygon | Star** rail (since 0.3.16) makes a
  polygon a star, as many points as it had sides, and a star a polygon.
- **Copy**, 5 mm down and to the right; **Center in hoop**, **Center
  horizontally in hoop** and **Center vertically in hoop**; **Group** and
  **Ungroup**.
- **Flip horizontal** and **Flip vertical**.
- **Turn left** and **Turn right**, a quarter each, and the angle: how
  far it's been turned since it was drawn. Pressed, it opens a slider to
  turn it by.
- **Delete**, in red.

Each is one change to undo. A button that can't do anything for what's
picked waits, faded.

## On the cloth

- The frame: a thin line round what's picked, square handles at its
  corners, round ones at the middles of its sides, and the knob over it.
- Each object picked shows its own outline, dashed, with small squares at
  its points.
- A shape with corners has a ball in each corner: dragged in, the corners
  round; dragged back out, they're sharp again. With **Option** held (Alt
  on Windows and Linux) as it's dragged, that corner alone rounds, and
  the radius beside the pointer says "One corner"; the others keep their
  own radii (since 0.3.16). Dragged without it, all round to one again.

  ![A box picked, its top left corner's ball dragged in with Option held: that corner alone rounds, "6 mm · One corner" beside the pointer, the other three sharp](images/select-one-corner.png)

- An eye or a flower picked whole (since 0.3.16) shows its frame and
  none of its parts' own outlines or balls; an eye has a sight on its
  pupil to drag where it looks, and a flower its handles (see the
  [Eye Generator](eye-generator.md) and the
  [Flower Generator](flower-generator.md)).
- Lettering in satin shows how its satin goes: each column's two sides,
  lines across as the stitches lie, and its ends.

![The heart picked, turned 34°, with its frame, its handles and the knob; the selection's bar under it](images/select.png)

## Good to know

- What's locked is never moved, resized or turned; with only locked
  things picked, everything in the bar but Copy waits.
- A right-click on an object opens a menu to change its stitch, and to
  cut, copy and paste; since 0.3.16 it has Duplicate and Delete, Group
  (or Ungroup), Lock and Hide, the order it's sewn in (Bring to Front,
  Bring Forward, Send Backward, Send to Back) and the design's threads
  too, and its Paste puts what's pasted where the menu was opened.
- Space held turns any tool into the [Hand](hand.md) for as long as
  it's held.
- To reshape an outline by its points, use [Nodes](nodes.md).
