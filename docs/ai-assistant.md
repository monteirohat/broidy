# An AI assistant in Broidy

Broidy's desktop app can hand your request to an AI assistant, which then
works on the design in front of you: it draws shapes, sets lettering,
changes stitches and threads, and checks the result, one step at a time,
while you watch the cloth. You write what you want in the **Agent** panel;
it does the rest.

This page takes you from nothing installed to your first request.

## What you need

Broidy doesn't come with an assistant of its own. It works with three that
other companies make, and you need one of them:

| Assistant | Made by | You sign in with |
|---|---|---|
| Codex | OpenAI | a ChatGPT account |
| Claude Code | Anthropic | a Claude account |
| Antigravity | Google | a Google account |

Each is a free download, but using it goes through your account with its
maker, and some need a paid plan. Check the maker's own page for what your
account includes. If you already pay for ChatGPT, Claude or Google's AI,
start with the one you have.

They all do the same job in Broidy. Pick one; you can change later.

## 1. Open the Agent panel

Press the sparkle button at the bottom of the tools' bar, on the left of
the window, just above the plug. (Or choose **View › Agent**.) The panel
opens on **Setup** the first time.

## 2. Install an assistant

In Setup, press **Install** beside the one you chose. Broidy downloads it
with its maker's own installer; this takes a minute or two, and the row
says how it's going. When it's done, the button reads **Use**.

If you'd rather install it yourself, open **Install from a terminal
instead** in the same panel: it lists the commands for your system, each
with a Copy button. On a Mac or Linux they are:

```sh
# Codex
curl -fsSL https://chatgpt.com/codex/install.sh | sh

# Claude Code
curl -fsSL https://claude.ai/install.sh | bash

# Antigravity
curl -fsSL https://antigravity.google/cli/install.sh | bash
```

After installing from a terminal, press **Check Again** in the panel.

## 3. Sign in

Signing in happens in the assistant itself, not in Broidy. Open Terminal
(on Windows, a terminal), run the assistant's command once, and follow
what it says (it usually opens your browser to sign in).

| Assistant | Command |
|---|---|
| Codex | `codex` |
| Claude Code | `claude` |
| Antigravity | `agy` |

You do this once. Broidy never sees your password or any key. If the panel
says the assistant isn't signed in, this is the step that's missing; press
**Check Again** when you've done it.

## 4. Ask for something

Press **Use** beside your assistant. The panel becomes a chat. Write what
you want and press Enter (Shift+Enter starts a new line):

- "A round badge, 60 mm across, with a navy border and the word CAMP in
  the middle."
- "Make the lettering satin and 8 mm tall."
- "Check this design and fix what would sew badly."
- "This" and "these" mean what you have selected on the cloth, so you can
  pick an object first and say "make this red".

Not sure what to ask? The button with a slash in a square, under the
field, lists what the assistant can do in Broidy, each under a short name:

| Name | What it does |
|---|---|
| `/design` | a new design, from what you describe |
| `/shape` | a shape: a circle, a star, a heart… |
| `/text` | lettering: level, round an arc or along a line |
| `/photo` | a picture sewn from its light and dark |
| `/trace` | a picture made shapes to sew |
| `/stitch` | how what's selected is sewn |
| `/color` | the threads of what's selected, or of the design |
| `/border` | a border round what's selected |
| `/repeat` | what's selected repeated: a row, a ring, a spiral |
| `/fit` | the design fitted to its hoop |
| `/simplify` | fewer threads, small pieces gone, lines joined |
| `/check` | what would sew badly, found and put right |
| `/explain` | what the design holds: size, stitches, threads, time |
| `/export` | a machine's file of the design |

Press one and it's written in the field; add what you want after it
("/shape a red heart, 30 mm") and send. Typing `/` yourself shows the same
list. These are shortcuts, not limits: you can always just write what you
want in your own words. (With Broidy in Portuguese the names are
Portuguese: `/desenho`, `/forma`, `/verificar`…)

The bar under the field has three more things:

- **+ attaches a picture** (PNG, JPEG, BMP or GIF, up to four). When you
  send the message, each picture is laid on your design as a reference
  image, where you see it too, and the assistant is told it's there to
  look at and draw over: "Trace this", "Draw the outline of this leaf in
  satin". It's a layer like any other reference image: hide it or remove
  it when you're done, or undo.
- **The model and the effort** (it says "Default" at first) lets you
  choose which of your assistant's models answers and how hard it thinks:
  a lighter model and a low effort are quicker, a stronger model and a
  high effort do better on a hard design. Default leaves both to the
  assistant. Your choice is kept for each assistant.
- **A small ring** shows how full the conversation is, once the assistant
  has said so (Claude Code does). When it's nearly full, start a new chat
  with the **+** in the panel's head.

**Art in a style.** Ask for a piece of art by its subject and a style
("a sitting cat in flat design", "a kawaii puppy with a scarf") and the
assistant draws it whole, by a guide to that style, and checks how it
sews. [Art drawn by an AI assistant](drawing-art.md) lists the styles and
says what to expect.

**Fixing an issue.** When the sign in the window's foot says the design
has issues, open the list: with an assistant set up, each issue has a
small sparkles button at its right. Press it and the assistant is asked
to put that one issue right; the chat shows what was asked, and the layer
the issue is about is selected so you see which.

While it works you see each step in the chat and on the cloth: a violet
dashed line runs round what it has just changed, with a band of light
passing over it and a tag with Broidy's capybara saying what it's doing (Drawing, Lettering,
Checking…). The round
button stops it at any time. Your next message carries on the same
conversation; the **+** in the panel's head starts a new one, and the
clock beside it lists your earlier chats.

## What it can and can't do

- It works only through Broidy. It can read and change the designs that
  are open, and nothing else on your computer: no other files, no
  commands, no web.
- It opens, saves or exports a design file only when you ask it to.
- **Everything it does can be undone.** Each step is one Undo, exactly as
  if you had made the change yourself.
- It can be wrong. Look at the result, play it in the Player, and sew a
  test before you trust a design with good cloth.
- It stops by itself after 15 minutes on one request.

## What leaves your computer

Your messages, and what the assistant reads of your design to do its work,
go to the assistant's maker, under your account and their terms. Broidy
itself sends nothing anywhere. Your chats are kept on your computer, with
Broidy's settings.

## Turning it off

**Turn Off AI Features**, at the foot of Setup and in the panel's menu,
puts all of it away: the panel, its button and the MCP server. Nothing can
connect while it's off. **View › Agent** turns it on again.

## If something goes wrong

- **The installer finished, but the assistant isn't found.** Quit Broidy
  and open it again, then press Check Again.
- **"Isn't signed in".** Run the assistant's command once in a terminal
  (step 3) and sign in.
- **"The MCP server couldn't start".** Another program is using its port.
  Press the plug at the bottom of the tools' bar to see why.
- **It can't pick up an earlier conversation.** Send your message again:
  it starts a new one, without what was said before.
- **It stopped half way.** What it changed is kept. Ask it to carry on, or
  undo the steps.
