# <img src="images/icons/nodes.png" width="32" alt=""> Nodes

**Key: N** · under Select in the tools' bar (a tool of its own since
0.3.8; before, a button of the selection's bar)

Reshapes one object by the points its outline goes through: its nodes,
their handles, and the stretches between them.

![A shape is clicked and its nodes show; a node is dragged, a stretch between two is bent, and a place on the outline clicked twice gets a node more](images/nodes.gif)

## How it's used

- **A click** on an object picks it alone, even out of its group (a
  letter of lettering made shapes, a part of a group), and shows its
  nodes in place of the frame.
- **A node dragged** goes where it's taken, its handles with it. The node
  pressed is the one picked, and shows its two handles.
- **A handle dragged** turns the outline through its node. Where the
  outline goes smoothly through the node (a round node), the other handle
  turns with it; at a corner (a square node) each goes its own way. A
  side with no handle shows one to take hold of. A handle let go of on
  its node is gone: that side comes in straight.
- **A stretch between two nodes dragged** bends; a straight one becomes a
  curve, its ends staying where they were.
- **Two clicks on the outline** add a node there; two clicks on a node
  take it away (down to two nodes of a line, three of a shape).
- **Delete** (or Backspace) takes away the node picked; with no node
  picked, the object.
- **A satin's joins** (since 0.3.16), where its columns meet, show with
  its nodes and are dragged, picked and deleted as with
  [Select](select.md). Where a join's end lies on a node, the node is
  taken; an end clear of the nodes is taken even with a node close by.
  With a join picked, Delete takes away the join.
- **Several nodes at once** (since 0.3.14): Shift and a click picks
  another node besides those that are, or lets one go; a band drawn from
  bare cloth picks the nodes it goes round. One of several picked,
  dragged, takes them all as far.
- Away from the outline it does what Select does: a press on the
  object's thread moves it, and a press on nothing lets go.
- The arrow keys move what's picked, as with Select.

Each drag, however far, is one change to undo.

## The bar under the cloth

While nodes show: **Split** and **Round Corners**.

- **Split** makes the node picked a corner, its handles left where they
  are; it waits while the node is a corner already.
- **Round Corners** (since 0.3.16) takes off the corners whose nodes are
  picked, and no others: Round, Inverted or Chamfer, as far back as its
  slider says, as Select's does. Two picked at the ends of one side
  share it half each; one beside a corner that isn't picked has that
  side to its end. With no node picked, it takes off every corner; it
  waits while none of the nodes picked is a corner.

## On the cloth

The outline in the accent; corners as small white squares, smooth nodes
as white balls; the node picked larger and orange, with its handles: a
thin line each side, a ball at its end.

![The shape's nodes, the one picked orange with its handles, and the bar under the cloth: Split, and Round Corners waiting while the node picked isn't a corner](images/nodes.png)

## Good to know

- Lettering, a photo, what's locked or hidden, and more than one object
  picked have no nodes to show: they keep the frame. Lettering's letters
  get nodes once they're made shapes with Create Outlines (Edit menu).
- A line drawn by hand shows as few nodes as go through it, without the
  hand's tremor.
- A satin column sewn between two sides (what Split into Columns makes)
  shows the nodes of both sides; pressing on the other side makes it the
  one reshaped.
- An object's needle points (not its outline) are set by hand by
  clicking it twice with [Select](select.md).
