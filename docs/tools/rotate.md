# <img src="images/icons/rotate.png" width="32" alt=""> Rotate

**Key: G** · its own place in the tools' bar, under Repeat · since
0.3.14

Turns what's picked about a point of the cloth that's put with a click.

![A heart picked; the point put with a click, then the heart dragged round it](images/rotate.gif)

## How it's used

- **Pick something first** ([Select](select.md)). With Rotate in hand and
  nothing picked, a press on an object picks it, and does no more.
- **The point** shows as a small target, at the middle of what's picked
  to begin with. **A click puts it** where it's clicked, on what's picked
  or off it: nothing of the design changes.
- **Pressed anywhere and dragged**, what's picked goes round the point as
  the pointer does, as far round as the pointer has gone, either way and
  any number of times. Let go, it's one change.
- **Shift** held while it's dragged keeps the turn to steps of 45° from
  where it began; pressed or let go part way, it takes effect at once.
- **Option (Alt)** held as it's let go turns a copy: what was picked
  stays where it was, and a copy of it, made as Duplicate makes one, is
  turned and picked. One change. While Option is held, a small plus is
  beside the pointer.
- The point stays where it was put while the same things are picked (a
  copy turned has it too); something else picked has its own middle
  again.
- Escape lets go of what's picked.

## On the cloth

While it's turned, a dashed line goes from the point to the pointer,
what's picked is shown sewn as it turns, with its frame, and how far
it's turned is said beside the pointer, in degrees: the way a clock's
hands go, or the other way with a minus, as the Transform panel says it.

![The heart part way round the point, with the dashed line to the pointer, how far it's turned said beside it, and the bar under the cloth saying it too](images/rotate.png)

## Its bar

Under the cloth (since 0.3.16):

- **Angle**: how far to turn, from −180° to 180° (45° to begin with).
  Type an angle and press **Enter**: what's picked is turned that far
  about the point, one change. Enter again turns it as far again. Escape
  gives up what was typed. While what's picked is dragged round, the
  field says how far, and keeps that angle after.
- **Copy**: turns a copy of what's picked by the angle about the point,
  and picks the copy; pressed again, a copy of the copy goes as far again
  round, so a few presses make a ring. It waits while nothing that can be
  turned is picked, or the angle is 0°.

## Good to know

- What's locked isn't turned (a copy of it, made with Option or Copy, is
  free and is turned).
- The point isn't kept in the design's file.
- The angle is the app's while it's open, and is 45° again when it's
  opened next.
