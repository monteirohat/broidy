# <img src="images/icons/scissors.png" width="32" alt=""> Scissors

**Key: X** · behind [Eraser](eraser.md) in the tools' bar

Cuts a line in two at a click.

![The scissors moved along a satin, showing where they'd cut, and a click cutting it there](images/scissors.gif)

## How it's used

- Point at a line: the scissors show where they'd cut it.
- **A click** cuts it in two there, and the pieces are picked. A closed
  line (a shape's outline) is opened there instead.
- One click, one change to undo.

![The satin cut in two, both pieces picked](images/scissors.png)

## A satin column

A satin column sewn between two sides (drawn with
[Satin Column](satin-column.md), or made by Split into Columns) is cut
right across, both sides at once (since 0.3.16):

- Point anywhere along it, between its sides or on one: the scissors
  show the cut as a line from one side to the other, lying the way the
  stitches go there.
- **A click** cuts it into two columns there, each sewn as the column
  was, in its thread, with its name, and both are picked. A column
  that goes round (two closed sides) is opened there instead.
- A rung drawn across the column goes with the piece it's in; one right
  at the cut goes.

![The scissors along an arched satin column, the cut shown right across it from side to side, and a click cutting it into two columns, both picked](images/scissors-column.gif)

## Good to know

- It has nothing to set, and no bar under the cloth.
- Each piece is an object of its own, sewn as the line was; the thread
  goes from the end of one to the start of the next as from any object
  to the next.
- To take part of a shape away, rather than cut a line, use the
  [Eraser](eraser.md).
