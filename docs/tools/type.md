# <img src="images/icons/type.png" width="32" alt=""> Type

**Key: T** · its own place in the tools' bar, with
[Type on a Path](type-on-a-path.md) behind it

Types words onto the cloth, sewn as lettering in the font, size and
stitch the Lettering panel has for the next words.

![A click on the cloth, "Hello there" typed letter by letter and shown sewn as it's typed, and then sewn](images/type.gif)

## How it's used

- **A click** starts words there: a box with the caret in it, and the
  words shown sewn as they're typed, in the thread chosen. The click is
  where their line is lined up: its middle while they're centred (as
  they are to begin with), its start or its end otherwise.
- The arrows, Home, End, the selecting keys and the clipboard's work as
  in any field. A click in the box puts the caret there; two clicks in it
  choose all the words.
- **Enter** starts a new line (since 0.4.1; before, it sewed the words):
  the box grows a line downward, and the lines are lined up as the
  Lettering panel has them, centred to begin with. The up and down
  arrows take the caret from line to line, and what's pasted of several
  lines is as many.
- **Ctrl+Enter** (**⌘Enter** on a Mac), or a click anywhere else, sews
  them; **Escape** gives them up.
- **A click on lettering** types its words again, in the same box, lying
  as the lettering lies. (With [Select](select.md) in hand, it's two
  clicks.)
- **An open line pointed at** lights up as with
  [Type on a Path](type-on-a-path.md), and a click there starts the words
  along it.

![The words sewn](images/type.png)

## The Lettering panel

New words are set as the Lettering panel has the next words: their
text, font (each named in its own font, with Browse Fonts to try words
out in one; since 0.3.16 it leaves out the fonts missing letters of the
words tried, and **Show** under its list shows them, each with the
letters it hasn't), bold and italic, the height of their capitals,
tracking, kerning and leading, their arc, and the stitch they're sewn
in. Lettering picked is set there too.

<img src="images/type-panel.png" width="300" alt="The words picked, set in the Lettering panel under the Stitch panel">

## Good to know

- It has no bar under the cloth: the Lettering panel is where it's set.
- **In satin** (the Lettering panel's Stitch, as it starts), letters of
  outlines are sewn **Divided** at their corners, since 0.4.0: every
  stroke a straight piece (or one that bends only as a curve does), one
  run through where two meet and the other ended on its side, none
  fanned round a corner, so no thread piles up in a letter's points.
  It's the Stitch panel's **Corners**, now a list of five (Round,
  Pointed, Square, Overlap, Divided); under Density, **Fractional
  spacing** says where across a bend the density is measured (33% is a
  usual choice for letters), so the inside of a bend isn't piled up.
  Lettering in a design saved before sews as it did; choose Divided in
  its Corners to have it sewn so.
- A design keeps the shape of its lettering, so it opens and sews on a
  computer that hasn't the font.
- **Create Outlines** (Edit menu, or the Path panel) makes lettering its
  letters, each a shape of its own, to reshape with [Nodes](nodes.md);
  **Restore Lettering** makes them words again.
- While words are typed, the keys are theirs: the tools' keys, Delete and
  the arrows don't do anything else.
