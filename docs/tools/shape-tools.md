# Rectangle, Ellipse, Polygon and Star

<img src="images/icons/rectangle.png" width="32" alt="Rectangle"> **Rectangle, key Q** ·
<img src="images/icons/ellipse.png" width="32" alt="Ellipse"> **Ellipse, key K** ·
<img src="images/icons/polygon.png" width="32" alt="Polygon"> **Polygon, key J** ·
<img src="images/icons/star.png" width="32" alt="Star"> **Star, key Z**

Since 0.3.14 · behind [Running stitch](running-stitch.md) in the tools'
bar, after [Line](line.md)

Four tools that draw a shape out on the cloth, sewn as a fill: a
rectangle or a square, an ellipse or a circle, a polygon of equal sides,
and a star.

![A rectangle and an ellipse drawn out from corner to corner, a polygon drawn out from its middle and turned as it's dragged, and a star given two points more with the up arrow while it's drawn](images/shape-tools.gif)

## How they're used

**Rectangle and Ellipse** are drawn out from the press to the release,
the two opposite corners of the box, whichever way it's dragged:

- **Shift** makes it a square or a circle, as far across as the longer of
  the two ways.
- **Option** (Alt on Windows and Linux) draws it about the press, its
  middle, as far each way.
- Both at once work too, and either pressed or let go of while it's drawn
  changes it there and back.

**Polygon and Star** are drawn out from their middle: the press is the
middle and the pointer a corner (a star's point), so dragging round turns
it and dragging out grows it.

- **Shift** stands it upright, a corner straight up.
- **↑** and **↓** pressed while it's drawn give it a side (or a point)
  more or fewer, there and in the bar.

For all four:

- It's shown sewn while it's drawn. Let go, it's a new object, a fill set
  as the [Fill stitch](fill.md) tool is (its angle and spacing), in the
  thread in use, named as a new fill is ("Fill 1"), last in the order
  sewn: one change. Nothing is picked after it, and the tool stays in
  hand.
- One too small to take two stitches isn't kept.

## Their bars under the cloth

Rectangle and Ellipse have nothing to set, and no bar.

**Polygon**: **Sides**, 3 to 20 (6 to begin with).

![The Polygon's bar](images/polygon-bar.png)

**Star**: **Points**, 3 to 30 (5 to begin with), and **Inner radius**,
how far in the corners between the points are, 10% to 90% of the way out
to the points by 5 (50% to begin with).

![The Star's bar](images/star-bar.png)

A polygon's sides and a star's points and inner radius can be changed
after it's drawn: pick it with [Select](select.md) and use **Sides and
Points** in the selection's bar (or the Path panel). Its **Polygon |
Star** rail makes a polygon a star and a star a polygon (since 0.3.16).

## On the cloth

- **In line before it's drawn.** With nothing pressed, where the pointer
  comes within a few pixels of being level or upright with a point of
  what's on the cloth (a corner, the end of a line, a node, an object's
  middle), a thin red line goes from that point to the pointer, with a
  small cross at each end and an "align" tag beside the pointer. A press
  there begins the shape exactly in line. While it's drawn, the corner
  that's dragged is taken into line the same way. Hold **Command** (Ctrl)
  to draw with nothing taken into line.
- The pointer is a crosshair with the tool's own icon on a small white
  plate beside it.

![The pointer level with the top of one rectangle and upright with the corner of the other: two red lines and the "align" tag](images/shape-tools-in-line.png)

## Good to know

- The four are behind Running stitch's place: press and hold the button
  (or click it with the other button) to choose one; the place then shows
  the tool last taken. Each one's key takes it in hand at once.

  ![The tools behind Running stitch's place, each with its key](images/shape-tools-behind.png)

- A shape drawn is an ordinary fill: its stitch, thread and settings are
  changed in the Stitch panel, and its outline with [Nodes](nodes.md).
  A polygon or a star with a node moved is an outline and no more, and
  Sides and Points no longer applies to it.
- For ready-made shapes (hearts, stars, flowers, animals…), use
  [Shapes](shapes.md).
