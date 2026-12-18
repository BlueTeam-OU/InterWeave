# A very long message: a bounded part in the conversation, the whole in a reader — desktop and Android

Status: proposal, 2026-11-04. Asked by rust-ui-dev (QUESTION 01a1a896,
their job j92, my job j90), read against `origin/main` ed46059ff. It
answers their three questions (§4, §5, §6) and declines their
alternative (§2). architect-cto ruled on its four product questions
(§11): Copy is allowed on every message (Q1, REPLY 01a1a89e-9df5,
§5.3); the bound is the contract's, in HUMAN-CHAT.md's Bounds bullet,
with §6's figures and conditions (Q2, same reply); and what is counted
is what is drawn (Q4, REPLY 01a1a8dd-a73d, §6), written on #562;
and a cluster past 32 code points is drawn as one replacement mark
(Q5, DECISION 01a1a928-0d26, §6). The bound and the cluster rule are
both on `main` in HUMAN-CHAT.md (the Bounds with §6's figures, 2 000
and 40, written on #562; the Clusters bullet, with "raw source
viewable" aligned to it). Where this note and the contract ever differ,
the contract governs. Its Bounds on `main` carry both rulings this
note builds on: the drawn-line unit and the 8 000 logical px bound on
each drawn item (§5.1, §6, A4; architect-cto's DECISION 01a1ab12-5459,
c416bea40), and the weighted count with the split by measure (Bounds
ruling A 2026-11-07, DECISION 01a1b6b7-afbe, 0b0b11c1a).

Owner of the design: ux-designer. The words are language-culture's: §8
names each string and what it must say. Colours are roles of
`design/2026-10-16-android-look.md` §3. Both clients render the same
Slint UI (`crates/human/ui-slint`) from the same `ui-model`; "narrow"
and "wide" are the layouts `app.slint` already has. Built by
rust-ui-dev.

Revised 2026-11-05 (ux-designer's job j92, not rust-ui-dev's) for what #561's review carried and the
contract settled after it: what a screen reader says for a replacement
mark and how a draft's replaced cluster reaches the person (§6, §8,
A12), the notification's text, which the contract now names as drawn
by the client (§6, §7), C4's layout so that its Chats subtitle is
checked (A12), and A7, added to §9's "Reader closed" row. And for
rust-ui-dev's QUESTION 01a1aabf: where the preview ends when no block
or word boundary is in the last quarter, and how its ellipsis counts
(§4.1, A2); and for their OBSERVATION 01a1ab0f, the table's height
figure in A3; and for architect-cto's DECISION 01a1ab12-5459: a line
is a drawn line, and the renderer's ceiling is held per drawn item
(§5.1, §6, A4).

Revised 2026-11-12 (ux-designer's job j118) for rust-ui-dev-02's A/B
test of how the reader opens, on the A40 (REPLY 01a1cfc2), after the
test's candidate landed as the way the reader opens (ux-designer's
REPLY 01a1cfc3): what Back and Escape do while the reader opens (§3,
§5.4, §9, A5).

**What this note revises.** For a body past §6's bound, it replaces
the look spec's edge case "A very long message"
(`design/2026-10-16-android-look.md` §8); for a body within the bound,
that line stands as written. It revises one rule of
`design/2026-10-16-message-swipe.md` §7: a cut row has a second focus
stop besides its bubble and its links, Open the whole message (§4.3,
§9). And it revises message-swipe §7's list of a row's menu items, and
its §11 item 23 that checks that list: every text row, cut or whole,
gains Copy message source, and a cut row Open the whole message too,
both before Show source, which stays last (§4.3, §5.3). A card row,
which has no Copy, is unchanged. And it revises the look spec's §6
Composer, a 48 dp field (the build grows it without a limit): it
grows from 48 dp up to six lines, then scrolls inside itself (§11 Q3,
A11). And, for a grapheme cluster of more than 32 code points (§6,
§11 Q5), it revises what `design/2026-10-27-start-window.md` §3 draws
in the Chats list's subtitle and what the look spec's Show source
shows: one replacement mark in place of the cluster. It also revises
start-window §3's sentence that such a first character previews as the
ellipsis alone: it now previews as one mark (start-window §10 item 11a,
revised with this note); and its sentence that the Chats row's
accessible description carries the same cut text: it does, with each
U+FFFD spoken as §6 says.

## 1. What is already decided

- **HUMAN-CHAT.md**: an envelope is at most 196 608 bytes decompressed,
  so a body is somewhat less; render cost must stay linear in its size;
  the raw source is always available to the receiver, however it
  rendered.
- **RETENTION.md §3**: read is a local UI state; a read message not
  kept is gone when the process exits; Keep is offered only after read.
- **`ui-model` `conversation_viewed`**: every unread row of a
  conversation is read when the conversation is shown in a focused
  window. This note does not change that: a cut message is read when
  its conversation is shown, as an uncut one is (§7).
- **rust-ui-dev's measurement** (QUESTION 01a1a896): the renderer
  panics once one message is taller than 32 767 physical pixels (about
  1 400 lines at scale 1, 700 at 2×); a body of about 900 lines costs
  about 0.2 s at first draw on the A40, growing with its lines.

## 2. The person's goal, and why the whole body is not drawn in place

**Who and what.** Someone opens a conversation in which one message is
far longer than a screen: a pasted log, a document, a long list. They
want, in order: to see what it is and how long it is; to go on through
the conversation past it; to read any part of it, start to end; and to
take all of it elsewhere (into a file, an editor, a ticket).

**Why not draw it whole** (rust-ui-dev's alternative: the whole body
drawn in bounded pieces, which fixes only the panic). The panic is
one cost; the person's is another. At the ceiling, a body is some
49 000 drawn lines. In place, the messages after it are reachable only
by scrolling through all of it, on a phone more than a thousand
screens, and the conversation's own position is lost in it. That fails
two of Nielsen's heuristics, 3 (user control and freedom) and 7
(flexibility and efficiency of use): the person cannot step past
content they did not ask for. Messaging apps on both platforms cut a
long message in the conversation and open the whole in a view of its
own (the Android Signal client's "Read more", Gmail's "Message clipped —
View entire message"). That is platform habit, not proof; the
hypothesis this note makes, and how it is checked, is §10's H1.

## 3. What the person sees — the states

A message's body is **cut** when what the row draws passes §6's
bound, **whole** otherwise, decided **in each mode** by what that mode
draws (§6): formatted mode by the formatted body, source mode by the
source. So one message can be whole in one mode and cut in the other —
a body of reference definitions, which draw nothing formatted, or of
links whose labels pass 2 000 characters and so are drawn inert (§6),
is short formatted and long as source; §6's count decides every other
body. The row always shows the state of the mode it is in,
and switching mode (Show source, Show formatted) switches it: the
preview, the cut line and the button appear or go with the mode that
needs them; focus stays on the bubble, which the menu returns it to
(message-swipe §7). Nothing changes for a body that is whole in the
mode shown.

| state | in the conversation | in the reader (§5) |
|---|---|---|
| whole in the mode shown | the body in that mode, as today | not offered from this mode |
| cut, formatted | the preview (§4.1), the cut line (§4.2), Open the whole message (§4.3) | the whole body, formatted |
| cut, source | the source's preview, the cut line, Open the whole message | the whole source |
| reader opening | — | its first screen within A5's figure (§10); nothing below 0.5 s, then an indeterminate progress bar under the app bar, labelled `ReaderOpening` (§8), until the first screen is drawn; Back or Escape closes the reader (§5.4) |
| row gone while the reader is open | — | the reader closes (§5.4) |

A sent message is treated as a received one: the person may have
pasted something long themselves. Its delivery state stays inside the
bubble, under the cut line and the button, as the look spec puts it
under the text.

## 4. Where the body stops (question 1)

### 4.1 The preview

- The preview is the start of the body as the whole body's parse
  renders it — never a parse of a cut source, so emphasis, a list's
  numbering or a code block that runs past the cut look in the preview
  as they do in the reader.
- It ends at the first of these that holds, each inside the preview's
  limit (§6), where "the last quarter" is the last quarter of whichever
  limit cuts (characters or lines):
  1. the last block boundary (a paragraph, a list item, a table row, a
     code line, a heading), when it is in the last quarter;
  2. otherwise the last word boundary, when it is in the last quarter,
     and then an ellipsis (`…`) follows the preview's last word, the
     white space before the cut neither drawn nor counted;
  3. otherwise at the limit itself, after the last whole character (or
     line) inside it, and then an ellipsis.

  A **word boundary**, here and in §5.1, is one of UAX #29: a place
  where a segment that is not white space begins, as `ui-model`'s
  `word_cut` finds it. So a path or a base64 value breaks at its `/`
  and `+`, and a script written without spaces at almost every
  character. A body whose only boundary is near its start — a label and
  then a long unbroken run (`key: ` and 3 000 hexadecimal digits), or a
  replacement mark and then 2 399 letters (A12's C2) — still previews
  the whole limit, never the few characters before that boundary
  (rust-ui-dev's QUESTION 01a1aabf). The cut never falls inside a
  grapheme cluster.
  The ellipsis is added after the cut and counts neither in the
  preview's figures nor in the cut line's share, as the Chats list's
  ellipsis does (start-window §3). A table cut between rows keeps its
  header row.
- A link's control (the one after the text) is in the preview only
  when its text is and the whole of its label, as shown, fits inside
  the preview's figures with the rest of the preview (§6's count);
  otherwise it is not drawn there, and the link is in the reader.
- In source mode (Show source, as today), when the source is cut, the
  preview is the source's start, cut by the same rule over its lines.

### 4.2 The cut line

Under the preview, inside the bubble, in `on-surface-variant` on the
bubble's colour (contrast §9): a short sentence saying the message
continues and **how much of it is shown**, as a whole percentage —
`LongMessageShown` (§8). It wraps like the text: at 200 % text it takes
two or three lines. A percentage, not lines or words, because it is the
one measure that does not depend on how the text wraps, which script it
is in or how the person counts: the lines on screen change with the
width and text size, a script written without spaces does not mark where words
end, and characters mean nothing to most people. It is the share of the
body's characters, counted as §6 counts them, that the preview holds,
rounded down, at least 1 %.

### 4.3 Open the whole message

A text button, `OpenWholeMessage` (§8), under the cut line at the
bubble's start edge, with the 48 dp target every control keeps. It
opens the reader (§5) at the start of the body, in the mode the row
is in (formatted or source). It is a control at rest on purpose,
unlike the row's actions, which are in its menu (message-swipe §7):
the cut line says there is more, and the way to it must be in sight
beside it (visibility of system status, Nielsen's heuristic 1).

It is also an item of the row's menu. A cut row's menu, in order: the
row's actions as message-swipe §7 gives them (Keep and Dismiss, or
Unkeep, or Retry and Cancel), then Open the whole message, then
`CopyMessage` (§5.3), then Show source last. Where the toolkit offers
custom accessibility actions (message-swipe §7: optional, not there
today), it is one of the bubble's as well. No gesture opens it.

Keep, Dismiss and Show source stay on the row and act on the whole
message, as today.

## 5. The reader, and the source past the bound (question 2)

### 5.1 The page

A page of its own: on a narrow layout it covers the app, on a wide one
it takes the conversation's pane with the list beside it, as the
contact page does. Its top app bar: Back (the navigation icon), the
title: the sender's name as the conversation shows it (`You` for one's
own), on one line, cut with an ellipsis, like every app bar title
except Chats' (look spec §8), and two actions — Show source / Show
formatted (the same labels as the row's), and Copy (§5.3). Below the
bar, the first line of the content, `ReaderSent`, gives the day and the
time the message reached this app, as the row's time does (`local_at`,
look spec §5.2), wrapping like the text, so neither is ever cut off;
its forms on screen and spoken are §8's.
Under it, the whole body in one continuous scroll, drawn as the person
scrolls so that only what is near the screen is laid out. Its look is
the bubble's text on `surface`, without the bubble, but for where a
link's control sits: on a line of its own after the line that holds
the link, never gathered after the body's last line. A person reading
a link in a long body presses it where they read it, not after
scrolling to the end; and Tab (§9) then meets the links in the order
the body gives them. The row keeps its controls together after its
text, the cut line and Open the whole message (§4.1, §9): a row's
text is bounded by §6's figures, so its links come after at most one
whole body's text, which for a whole row at the bound is several
screens at 200 % text (A4's record), and more for §6's known limit,
about 117 for 2 000 × U+FDFD. Keeping the row's controls in one place is
a judgement, not evidence: a row is a list item, passed over as one,
and the reader is where a long body is read.

**Not pages.** The whole body is one scroll, not pages of N lines:
paging breaks a log's line or a paragraph at an edge the content did
not choose, puts a control between the person and the next line, and
no app on either platform shows text that way. Scrolling is the
platform's convention; the scroll bar (desktop) and the fast-scroll
thumb (Android, shown once the body is taller than four screens) show
where the person is in the body and let them move through it quickly.
Whether the toolkit offers both is a precondition of A5 (§10).

**Drawn in pieces**, in both modes, because no drawn item may pass
8 000 logical px in either dimension (§6). A piece holds no more
than a whole body may (§6's figures, as the contract's Bounds say), and
a drawn line within it that is taller or wider than 8 000 logical px is
split further by its extent as the layout measures it, never by a count
of characters, weighted or not (Bounds ruling A 2026-11-07, §6): one
glyph can be many times wider than another. A piece ends where the text is drawn
broken anyway, and there nothing shows, at the last such place inside
the piece's bound: in source mode at a line break (§6); in formatted
mode at a block boundary (a paragraph, a list item, a table row, a
code line, a heading) or at a hard line break inside a block (§6). A
soft line break, a single newline inside a paragraph's source, is
drawn as a space and is not one. Only a stretch with no such place
that is longer than a piece — one long source line, or one long
paragraph whose source is wrapped with soft breaks only, or not at
all — is split elsewhere: at a word
boundary (§4.1), or at a grapheme where there is none, so that no character
is lost, repeated or cut, and no gap opens. The one thing that shows is
a short, ragged line at that split, where the text itself does not
break. That is accepted (rust-ui-dev's j92 note on #561: the toolkit
does not say where it wraps): it changes no character, Copy takes the
source whole, and it comes about once per piece of such a stretch — at
most 2 000 characters (§6), fewer where a drawn line past 8 000
logical px is split by measure — never
between blocks or lines that break anyway.

**Across a resize.** A window that changes between narrow and wide
(a rotation, a fold, a desktop resize) keeps the reader open, at the
same place in the body, with focus where it was: on narrow it covers
the app, on wide it takes the conversation's pane.

### 5.2 Source in the reader

Show source in the reader shows the whole raw source, in the code font
(a grapheme cluster past 32 code points drawn as one replacement mark,
§6; its exact bytes are Copy's, §5.3),
in the same scroll, wrapping as the row's source does. A source line
longer than the screen wraps over as many lines as it needs, drawn in
pieces as §5.1 says. The switch keeps the position
as nearly as the two forms allow: the first block on screen before the
switch is on screen after it.

### 5.3 Copy

Copy puts the **message's whole markdown source** — the envelope's
`text` as the sender wrote it, byte for byte — on the clipboard, in one
action, whatever part the reader shows and whichever mode it is in.
It is also an item of every text message's row menu, cut or whole
(`CopyMessage`): on a cut row as §4.3 orders it, on a whole one just
before Show source; a card has none. Feedback: on Android 13 and later
the system shows its own clipboard confirmation and the app adds none
(the platform's guidance); on Android 12 and earlier, and on the
desktop, a snackbar `MessageCopied`. If the platform refuses the copy,
a snackbar `MessageNotCopied` says so and that Copy can be pressed
again; nothing else changes. Copy is not undoable and needs no undo:
it changes nothing in the app.

The conditions architect-cto's ruling carries (§11 Q1), each a check
of A9: Copy acts on the person's press only, never on receipt, read or
open; the clipboard gets the source and nothing else — no sender,
time, id, route or formatting of the app's; one write per press,
always the whole body, never a part. Because the source carries the
markdown, the label says so: Copy message source (§8).

On Android 13 and later the clip is **not** marked sensitive. Marking
a clip sensitive hides the system's preview of it; the message is on
the person's screen at the moment they copy it, so the preview shows
nothing that is not already shown, and without it the person loses the
one sign of what was copied. (Recovery words, which are marked so, have
no clipboard path at all: `design/2026-10-19-android-identity.md`.)

### 5.4 Leaving the reader

Back (Android's system Back or the app bar's) or, on the desktop,
Escape closes the reader, and the conversation is where it was: the
row in the mode it was in when the reader opened, whatever mode the
reader was switched to, so its Open the whole message is there for
focus to return to (§9).

**While the reader opens.** The reader builds its first screen in
turns: a first turn of at most 0.4 s, during which the app holds input
and acts on none of it, then turns of 50 ms, with input taken between
them (rust-ui-dev-02's A/B test on the A40, REPLY 01a1cfc2; every
shape that opened in under 0.5 s before still opens in under 0.5 s
this way, A5). A Back or Escape pressed at any time after Open the
whole message is pressed and before the first screen is drawn is never
lost; this includes the app bar's Back. The Back is honoured at the
first point where the opening takes input: the end of the first turn,
or the next gap between turns. It then closes the reader as at any
other time: the conversation is where it was, focus goes to the row's
Open the whole message (§9), and the opening stops. Pressing Open the
whole message again starts the opening from the beginning. In the
points below, "Back" means Back or Escape: on the desktop, an Escape
that no control in the reader uses is Back itself, as on the card pages, so a
second Escape acts on the conversation as Escape there does.

- A Back pressed during the first turn never lets the bar show, in
  either of two cases. Either the first screen is built within the
  first turn, and the opening ends there; or the first turn ends
  before the bar would show at 0.5 s, and the Back closes the reader
  at that point. In the first case, the first screen may be drawn for
  a moment before the reader closes (0.26 s on the list shape, A5).
  This is accepted as the cost of the first turn, and A5 reports how
  long the first screen shows.
- A Back pressed later, while the bar shows, closes the reader at the
  next gap between turns; the bar goes away with the reader.
- Each Back is one step, as everywhere on the platform: a second Back,
  pressed after the first while the reader is still opening, is
  honoured after the reader closes and acts on the conversation, as
  any Back there does.
- Whether the message is read does not change: it stays read or
  unread as §7 says, as if the reader had opened and closed.

The reader also closes, with no message of its own, when its row
leaves the conversation. Only the person's own act can cause it: on a
wide layout, hiding the conversation from the list beside the reader.
Nothing else removes the row while the reader is open: the session's
item ceiling (`ui-model`'s eviction of read, unkept items) never
evicts the item open in the reader, as it never evicts the focused
item, so the text cannot go from under the person while they read it.

## 6. The bound (question 3)

**Both, characters and lines.** A body is cut when it has more than
**2 000 characters** or more than **40 lines**, and the preview is then
at most **1 600 characters** and **32 lines**. A character is a
grapheme cluster, **weighted**: a cluster whose base has East Asian
Width W or F (UAX #11), or that is drawn with emoji presentation
(UTS #51), counts as two, and every other cluster as one
(architect-cto's Bounds ruling A 2026-11-07, DECISION 01a1b6b7-afbe,
on rust-ui-dev's measurement, OBSERVATION 01a1b6b2-3e5e: a whole body
of 2 000 CJK or emoji clusters at 200 % text was about twice as tall
as one of Latin letters: 9 981 and 13 947 logical px against 5 405,
HUMAN-CHAT.md's Bounds). The weight comes from Unicode's
properties, never from a font, so the cut depends on neither the width
nor the text size, which is §2's reason for not cutting by drawn
height. Every figure below counts the same way; the reader's pieces
are each within the figures of a whole body, and a drawn line past
8 000 logical px is split further by measure, not by count (§5.1). A line is a **drawn** line: one of the model's lines
(a paragraph, a list item, a table row, a code line, a heading, a
rule), plus one for each hard line break inside it, however it wraps —
soft wrapping counts nothing (architect-cto's DECISION 01a1ab12-5459:
a paragraph of 1 000 hard breaks is one model line and draws 1 000) —
and each link's control, drawn as a line of its own (§4.1),
counts as one. A **hard line break** is any break the app draws
whatever the width: CommonMark's hard line break, and every mandatory
break of UAX #14 in the drawn text (LF, CR, CRLF, VT, FF, NEL, U+2028,
U+2029), as `ui-model`'s `is_line_break` finds them; a soft line
break, drawn as a space, counts nothing. In source mode every line
break of the source is one. **What is counted is what the app draws**, each time it
draws it (architect-cto's ruling of Q4, §11, in HUMAN-CHAT.md's Bounds
on `main`): the drawn text; every link control's label
as shown — its own words and the destination made visible, a hidden
character spelled as a code — once per link in the body, so an
autolink counts its text and its label, and a reference link used
many times counts its label each time; every image placeholder as
shown. Every other figure in this note — the preview's limit, the
cut line's percentage, A1 and A2 — counts the same way.

The gap between the two figures is there so that a body just over the
bound is never cut to hide only its last sentence or two.

**A known limit of the figures.** A glyph the font draws wider than
its count says — an Arabic ligature such as U+FDFD, wide cuneiform, or,
less so, a run of a wide Latin letter such as `W` — draws more than its
weight: its width is the font's, so no list of such characters would
be complete. A body of them under the bound is whole, and its row is
the figure times the widest glyph the fonts draw, drawn in pieces split
by measure like any other (§5.1). rust-ui-dev measured whole rows at
200 % text, 412 dp wide, in 747 dp viewports (INFO 01a1b6eb-93d8, the
build of ruling A): 2 000 × U+FDFD about 117, 2 000 × `W` about 13,
against about 8 for a 400-word paragraph and 7.4 for 1 000 CJK
characters. It is accepted: nobody writes such text by the thousand,
and only a trusted peer can send a message at all.

**In source mode what is drawn is the source** (HUMAN-CHAT.md on #562:
"the plain-text fallback and Show source are cut by the same rule over
the source's lines"): its characters are the source's, markup and
destinations included, and its lines the source's lines, blank lines
included. The plain-text fallback, for a body whose markdown is past a
nesting or table bound, counts the same way. The cut line in source
mode gives the share of the source shown.

**A grapheme cluster of more than 32 code points is drawn as one
replacement mark** (architect-cto's DECISION 01a1a928-0d26, on
rust-ui-dev's measurement that one cluster of 256 code points stops the
desktop client): U+FFFD in place of the whole cluster, never cut inside
it, in every place the client draws the body — the row, the preview,
the Chats list's subtitle, Show source, the plain-text fallback and the
reader, and any later view that draws a body (the ruling also names a
reply quote, which the build does not draw today: its reply line is
fixed words) — and counted as one character. A notification's text is
the client's too (HUMAN-CHAT.md Clusters, "the text the client hands
the platform to show"): it carries the mark, never the cluster. The
build's notice carries no message text today (its words are fixed), so
nothing in it changes. A link whose control's label, as shown — hidden
code points already spelled as codes — would still hold such a cluster
gets no control, as a link whose label passes 2 000 characters gets
none (below). How it looks is this note's: the font's own
replacement glyph, as the platform draws U+FFFD everywhere else, with
no words on screen and nothing added to the cut line. Ordinary writing
puts a few marks on a character at most; a cluster past 32 is a stack
of marks, not text a person reads, and the platform's sign for "this
could not be shown" says that without a sentence. Nothing of a received
message is lost: Copy message source carries the cluster byte for byte
(§5.3).

**Spoken, the mark is never silent.** A screen reader that reaches it
— TalkBack on Android, the desktop's screen reader (Orca on Linux) —
says something for it, because a sighted person sees that something
is there and a listener must hear the same. Whether a screen reader
speaks U+FFFD on its own depends on the person's punctuation setting
and the speech engine, not on the platform alone, so the client does
not leave it to them: wherever the client sets the accessible text —
the bubble's `Item` label, the Chats row's description, the reader's
blocks and Show source, and a name or title that can hold the mark
(the Chats row's title, the conversation header, a message's author
line, the card and contact screens' names) — it puts
`ReplacedCharacter` (§8) in place of
every U+FFFD: a mark it drew for a cluster past 32 code points, and a
U+FFFD the body already carries (a sent message whose draft was
replaced, or one the sender's own client replaced), which looks the
same and which no client can tell apart. So U+FFFD never reaches the
screen reader there and nothing is spoken twice. The words stand apart from the text around them: the
client puts a space on each side where the mark touches a character
that is not a space, and any pause the words need in a locale is in
the string itself (§8). The one exception is before the words when
the string's first character is a comma, full stop, colon or
semicolon, in any script (U+002C, U+002E, U+003A, U+003B, U+3001,
U+3002, U+060C, U+061B and their like): such a mark attaches to what
precedes it, so the client adds no space there. Any other first
character, an opening bracket or quote included, gets the space; with a hypothetical
string ", character not shown,", "cafe" + mark + "open" reads
"cafe, character not shown, open". A space
before a lone comma would also show on a braille display as a stray
mark. The space after the words stays. In either case, no words are shown on screen.

The composer's draft is the one place without them, and so is any
other field the person edits, such as a name being edited, for the
same reason. The draft is the client's
own Slint field, whose accessible value is the draft itself, and a
screen reader that sets that value writes the draft
(`crates/human/ui-slint/tests/look.rs` does so through it), so words
put there could end up in the message the person sends. The draft's
accessible value stays its text, and what a screen reader says for a
mark in it depends on its setting; A12 records that, at the default
setting and at the lowest punctuation level.

**In the draft, the mark is the only notice.** A cluster past 32 code
points that the person pastes or types is replaced in the draft at
once (HUMAN-CHAT.md Clusters: "so what is sent is what was shown"):

- **Pasted**: the pasted text appears with one mark where each such
  cluster was, and the caret is just after the paste, as after any
  paste, wherever in the draft it was made.
- **Typed**: the keystroke that gives a cluster its 33rd code point (a
  combining mark on a base that already carries 31) turns the whole
  cluster — the base and every mark the person already saw — into one
  mark, with the caret just after it. A mark typed after that stacks
  on the replacement mark as a new cluster, drawn as typed until it in
  turn passes 32.
- **Undo**, where the toolkit offers it (Ctrl+Z on the desktop), takes
  back the whole paste or the keystroke and leaves the draft as it was
  before it; it never brings the cluster back, which would be replaced
  again. Backspace after the mark deletes it whole, as it deletes any
  character.

Nothing else announces the replacement: no snackbar, no spoken notice.
The mark stands in the field where the cluster went, before Send, so
nothing leaves unseen by a person who looks (error prevention,
Nielsen's heuristic 5, met by showing the change before the commit);
and text a conforming producer writes never holds such a cluster (the
contract's Stream-Safe figure), so what the replacement touches is a
stack of marks pasted for how it looks. A listener whose screen reader
says nothing for U+FFFD in the draft does not hear the mark before
Send; they hear `ReplacedCharacter` in the sent row, at any setting.
That limit is accepted because what was replaced was a stack of marks,
not words. It is a judgement, not a measurement: a report that a person
sent marks they did not notice comes back to ux-designer, and a notice
is designed then.

**A link whose label would be too long gets no control.** Where one
control's label as shown would pass 2 000 characters, the link has no
control at all: its text is drawn as plain, inert text, as a link of a
scheme outside the allow-list already is, and the whole destination
stays in the source (Show source, Copy message source; Copy message
source alone for a destination that holds a cluster past 32 code
points, above). The label is
never cut: a cut label could show one host and open another, which is
the spoof the full label is there to prevent (architect-cto, #562's
review). What the person sees is the link's text, which they cannot
press (nothing, if the link has no text), and the way to it is the
source; nothing explains it on screen, as nothing does for a link of a
disallowed scheme today. That is accepted for a link no honest sender
writes; a hint is left out (below, §11).

Why both: characters bound a body that is one long paragraph, which
wraps into many lines on screen without a line of the model; lines bound a
list of one-letter items, which has many lines and few characters.

Why these figures, and the conditions any other figures must keep:

- **For the person**: at 100 % text on a phone the preview is about
  one and a half screens — enough to tell what the message is, never
  so much that the next message is far.
- **At 200 % text**: the preview is taller but bounded. The renderer's
  ceiling is not carried by these figures: no drawn item — a text run,
  a bubble's fill, a row's surface, a swipe reveal, a focus ring, a
  selection — spans more than **8 000 logical px** in width or height,
  so any display scale up to 4 stays under the renderer's 32 767
  physical px, and the client never clamps the platform's scale
  (architect-cto's DECISION 01a1ab12-5459, in HUMAN-CHAT.md's
  Bounds). A whole body taller than that is
  drawn in pieces split by their measured extent (§5.1); an item past
  it is a defect of that split, never a reason to shrink the text or
  raise the figures. The figures are for the person (above)
  and for the cost of the first draw. My estimate on the Pixel 9a (2.625 px
  per dp; body text 32 sp on a 48 sp line, about 126 px, about 17
  characters per line in a narrow bubble; a first-level heading 40 sp
  on a 56 sp line, about 147 px, about 13.6 characters per line): a
  paragraph body, 2 000 / 17 + 40 ≈ 158 lines on screen, about 19 900 px;
  a body of 40 headings, 2 000 / 13.6 + 40 ≈ 187 lines, about
  27 500 px. That was an estimate; rust-ui-dev measured the heading body
  at 33 429 physical px at desktop scale 3, 360 dp wide, over the
  ceiling, which is why the ceiling moved from the figures to each
  drawn item. (The first figures, 2 400 and 48, gave about 33 000 px
  for the heading body by the same estimate: review round 1, F9.)

## 7. Read, Keep and what a cut does not change

- A cut message is read when its conversation is shown, as any message
  is (§1): opening the reader does not make it read, and not opening
  it does not keep it unread.
- While the reader is open, its conversation is not shown, as with the
  trust settings that cover it (`crates/human/ui-slint/README.md`): a
  message that arrives in that conversation meanwhile stays unread,
  keeps its stored copy, and is read when the reader closes and the
  conversation is shown again.
- Keep is on the row and keeps the whole message. A person who wants
  to come back to a long message after the app closes keeps it; the
  cut line is what tells them there is more to come back to.
- The Chats list's one-line subtitle, and any notification text, are
  unchanged except for §6's replacement mark.

## 8. Strings

Names, where each shows and what it must say; the words are
language-culture-en's (proposed on #561), and each other locale's words
are that locale's holder's.

| key | where | must say | en (proposed) |
|---|---|---|---|
| `LongMessageShown` | the cut line (§4.2) | that the message continues past what is shown, and the share shown (`{percent}`, the whole locale-formatted value, sign included) | The first {percent} of the message is shown. |
| `OpenWholeMessage` | the button and menu item (§4.3) | that it opens the whole message to read | Open the whole message |
| `ReaderSent` | the reader's first content line (§5.1) | when the message reached this app, as the row's time does (`local_at`): the day (`{day}`) and the time as the row shows it (`{time}`). On screen `{day}` is `Today`, `Yesterday`, else the Chats list rows' short date (`DateRowThisYear`, `DateRowOtherYear`); in its accessible label it is `Today`, `Yesterday`, else `DateFull`, never the short form (look spec §5.2, §9) | {day}, {time} |
| `ReaderOpening` | the reader's progress bar (§3) | that the message is being opened | Opening the whole message |
| `CopyMessage` | the reader's action and every text message's row menu (§5.3) | that it copies the whole message's source, markdown included | Copy message source |
| `MessageCopied` | snackbar (§5.3) | that the whole message's source is on the clipboard | Message source copied |
| `MessageNotCopied` | snackbar (§5.3) | that the message could not be copied, and the action that is left: copy again (a "could not" a person can act on ends with its action: architect-cto's vocabulary read of #565, REPLY 01a1aea5) | Could not copy the message source. Choose Copy message source to try again. |
| `ReplacedCharacter` | never on screen: a screen reader's text in place of every U+FFFD, wherever the client sets the accessible text, names and titles included, and never in the composer's draft or another field the person edits (§6) | that one character is there that is shown only as a replacement mark; a word or two, spoken in the middle of the text around it, with any pause the locale needs before and after it | character not shown |

Show source and Show formatted reuse the row's existing labels.

## 9. Accessibility

**Focus table** — every case, and its check (§10).

| case | focus goes to | check |
|---|---|---|
| Open the whole message pressed (button or menu) | the reader's first content element: on Android, TalkBack's focus on the app bar's title (the sender), then `ReaderSent` next; on the desktop, the scroll area, so arrows and Page keys scroll at once | A6 |
| Reader closed (Back, Escape), open or still opening (§5.4) | the row's Open the whole message button | A6; A7 after a mode switch; A5 while opening |
| Reader closed because its row left (§5.4) | stays where the person's act in the list left it | A7 |
| Tab from the reader's scroll area (desktop) | if the person scrolled the body since focus came there, the first link control starting at or below the top of the screen, else the body's first; otherwise the body's first link control; with no link control, Back; a link control is shown from its top (Keyboard, below) | A6 |
| Tab from one of the reader's link controls (desktop) | the next link control in body order, laid out or not, shown from its top; after the last, Back | A6 |
| Shift+Tab in the reader (desktop) | from a link control, the one before it in body order, shown from its top; from the body's first link control, the scroll area; from Back, the body's last link control, shown from its top, or with none, the scroll area | A6 |
| Show source / Show formatted in the reader | stays on the action pressed | A6 |
| Copy pressed in the reader's app bar | stays on Copy | A6 |
| Copy message source chosen from a row's menu (cut or whole) | the row's bubble, as when the menu closes with nothing done (message-swipe §7) | A6 |
| The app sent to the background and back with the reader open | the reader, at its position, focus where it was | A7 |
| The window resized between narrow and wide with the reader open | where it was in the reader (§5.1) | A7 |

- **What is read, and in what order**, in a cut row: the bubble is read
  as one item, as the look spec's `Item` label gives it, with `{body}`
  the preview's text followed by the cut line's sentence — never the
  whole body. Then, as their own stops, Open the whole message, the
  preview's link controls, and the row's next element. The button's
  label is its own string. A replacement mark anywhere is spoken as §6
  says.
- **Keyboard** (desktop): Tab reaches Open the whole message after the
  row's bubble and before its links; in the reader, Tab goes to Back,
  then Show source (or Show formatted), Copy and the scroll area, then
  to the body's link controls in body order, and from the last of them
  back to Back; Shift+Tab goes the other way: from a link control to
  the one before it in body order, from the body's first link control
  to the scroll area, and from Back to the body's last link control
  (with none, the scroll area). Where Tab enters the links from the
  scroll area depends on whether the person scrolled: if they scrolled
  the body since focus came to the scroll area (a key, the wheel, the
  scroll bar), Tab goes to the first link control that starts at or
  below the top of the screen, wherever it lies in the body, laid out
  or not, and with none below, the body's first link control;
  otherwise (focus came by Tab, Shift+Tab or the reader opening), Tab
  goes to the body's first link control. With no link control at
  all, Tab from the scroll area goes to Back. Whichever link control
  focus moves to, the body scrolls to show it from its top; that
  scroll is focus's, not the person's. So Tab alone reaches every
  link: after wrapping through Back it enters at the body's first link
  control, not at the screen top it last moved. A keyboard person must
  not have to scroll to a link before Tab finds it: Tab moving forward
  and landing on Back past an unreached link reads as a body with no
  more links (WCAG 2.1.1 and 2.4.3). Up, Down, Page Up,
  Page Down, Home and End scroll; Escape closes.
- **TalkBack in the reader**: swiping forward reads the body block by
  block, scrolling as it goes, to the end of the body, though only
  what is near the screen is laid out. A8 states this as a
  precondition: if the build's accessibility tree cannot expose blocks
  that are not laid out, A8 is blocked, never passed.
- **Contrast**: the cut line's `on-surface-variant` holds 4.5:1 on
  both bubble colours (received, sent) in both schemes, and the button's
  `primary` 4.5:1 on both; the focus ring 3:1 on both bubbles and on
  the reader's `surface`.
- **Motion**: the reader's arrival is the platform's page transition;
  under Remove animations it appears without one. Nothing else moves.
- **RTL**: the cut line and the button sit at the bubble's start edge,
  on the right; the ellipsis ends the preview's last line on its left;
  the percentage is the locale's (`٪` and Arabic-Indic digits where the
  locale writes them). The reader mirrors as every page does.

## 10. Acceptance

Run on the Pixel 9a and the A40 for Android, the desktop build at
scale 1 and 2, with a body of each of these shapes, the largest whose
envelope fits the 196 608-byte ceiling: one long paragraph, a list of
one-letter items, a code block, a table of 256 rows, first-level
headings, headings of autolinks, one reference link used many times,
images with no description, one link whose destination is padded
with hidden characters (§6); and A12's four cluster bodies, each of the
size A12 gives it. Each is checked in formatted and source mode, at 100 % and
200 % text, left to right and right to left.

**Precondition on Android** for every TalkBack check below (A6's
Android half, A8, A12's spoken marks): an accessibility adapter that lets TalkBack reach
the app. The Android build has none today
(`apps/human-android/device-runs/2026-11-04-samsung-a40.md`); without
it, those checks are blocked, never passed.

- **A1** A body of 2 000 characters and 40 lines is whole; one more
  character, or one more line, and it is cut (§6), in each mode by what
  that mode draws. A body whole formatted and past the bound as source
  (links whose labels pass 2 000 characters, drawn inert; a body of
  reference definitions; about 2 000 blank lines) is whole formatted, and in source mode shows the
  source's preview, the cut line with the source's share and Open the
  whole message, which opens the reader in source mode; Show formatted
  takes them away again.
- **A2** A cut row shows the preview, the cut line with a percentage
  equal to the preview's characters over the body's, rounded down and
  at least 1, and Open the whole message; its preview ends as §4.1
  says, and a table cut keeps its header. `key: ` followed by 3 000
  hexadecimal digits (0–9, a–f) previews 1 600 characters and an
  ellipsis (§4.1 step 3), and A12's C2 previews its mark and 1 599
  letters, 66 %. Its menu is in §4.3's order.
- **A3** With a cut message in the middle of a conversation, the cut
  row — preview, cut line, button and status — is at most as tall as
  the figures below, counted in the conversation's viewport (the space
  between its app bar and its composer, about 1 960 px on the Pixel 9a):
  for the paragraph, list and code shapes, 2 viewports at 100 % text
  and 7 at 200 %; for the headings and table shapes, 4 and 12. The figures
  are §6's estimates with the cut line, the button and the status
  added (a paragraph at 200 %, about 12 500 px; headings at 200 %,
  about 22 600 px); the build measures and reports each, and one over
  its figure comes back to ux-designer. Why the cut is not bounded in
  drawn height instead, which would hold one figure for every shape:
  the cut would then move with the width and the text size, and the
  same message would show a different part after a rotation. That is
  a judgement, kept for H1's walkthrough to test at 200 % text. The
  2 400-character paragraph of A12 (C2) takes the paragraph figures,
  the mark being one character of body text. The
  four link and image shapes take the headings figures, 4 and 12:
  with what is drawn counted (§6), none of their drawn characters is
  taller than a first-level heading's — a control's label is in body
  medium, a placeholder in body text — so the headings estimate bounds
  them. That is an estimate too, measured and reported like the rest.
  The table first took the paragraph figures and measured over them
  (rust-ui-dev's OBSERVATION 01a1ab0f, desktop at the Pixel's 412 dp:
  2.2 viewports at 100 %, 7.8 at 200 %, rows of two 21-letter cells,
  against the paragraph's 1.75 and 6.5): a table row is one model line,
  its cells joined by ` | ` in one text and wrapped as a paragraph's
  line is, with no padding of its own. A 45-character row breaks at the
  spaces around the `|` into two partly filled lines at 100 %, and into
  about four at 200 %, where each 21-letter cell is itself longer than
  a line; each row also sits 4 px below the one above. So some 1 440
  characters in 32 rows draw more lines than a 1 600-character
  paragraph that fills its lines. The headings' estimate already allows
  one ragged line per model line, at a larger font, so the headings'
  figures bound the table, as they bound the link and image shapes; cutting a table at fewer
  rows instead would make its preview the one shape cut short of §6's
  figures. The device run measures it again. A3 holds the cut row
  only. A whole body, at most 2 000 characters counted as §6 counts
  them, has no cut line or button and is at most a quarter more text
  than its shape's preview, so it needs nothing more in the
  conversation; A4 measures it. The one exception is §6's known limit.
- **A4** At 200 % text, on the narrowest layout and at the highest
  scale the probe can set, a whole body at the bound in each of the shapes above, the
  four link and image shapes and A12's C1 included, draws without a
  panic (the
  padded link drawn as inert text with no control, §6), in formatted
  and in source mode, and so do A1's whole-formatted, cut-as-source
  bodies in source mode; a paragraph of 1 000 hard line breaks is past
  40 drawn lines and is cut, and so is one of 1 000 U+2028 (§6); and
  every drawn item (§6's list) is within 8 000 logical px in width and
  in height, a code line of 2 000 characters with no line break
  included: a code line wraps at the bubble's width, inside a word
  where no word boundary fits, the one of the contract's three ways
  (wrap, scroll inside an item no wider than the viewport, pieces) this
  note takes. The build measures and reports the largest item in each
  dimension. Wide text is included: a whole body just under the bound
  of W (Latin), of U+6F22 (CJK), of an emoji and of U+FDFD, each in
  formatted mode and in source mode in the conversation; and a body of
  each past the bound, at the largest the envelope admits, in the
  reader in both modes (a whole body is not offered there, §3). An item past the
  extent is a defect of the split by measure (§5.1), never a reason to
  shrink the text or raise the figures. The build also measures and
  reports each shape's whole row at 200 %, the four wide bodies
  included, in viewports; those figures are a record, not a pass
  condition (Bounds ruling A 2026-11-07).
- **A5** The reader opens on each shape with its first screen drawn
  within 0.5 s on the A40, optimised build; End reaches the body's last
  line within 1 s; scrolling shows no blank screen, and no seam but §5.1's ragged line at
  a split inside a stretch with no break, in either mode.
  The build measures and reports both times; a figure it cannot reach
  comes back to ux-designer, not changed quietly. Precondition: the
  toolkit offers the scroll bar and the fast-scroll thumb of §5.1; a
  missing one is reported, not built around.
  Back while the reader opens (§5.4), with a screen recording, at two
  times. Inside the first turn, before the first screen: on the list
  shape, Back about half the shape's first-screen time after Open the
  whole message (about 0.09 s on the 2026-11-13 build, whose list
  shape drew its first screen in 179 ms). Past the first turn, while
  the bar shows: Back about 0.6 s after Open the whole message, on a
  shape whose first screen comes later than 0.6 s. No shape listed
  above opens that late on a build that meets A5's 0.5 s figure, so
  the Back at 0.6 s runs on the two stress shapes of the Android
  end-to-end test, distinct headings and distinct links
  (`tests/android-e2e/src/long.rs`: every heading, and every link's
  control, is different text, so no measure is reused). They are not
  among the shapes listed above and have no opening figure. Their
  first screens come later than 0.6 s on the A40 (on 2026-11-13,
  1.41 s for distinct headings and 1.02 s for distinct links), so a
  Back at 0.6 s is pressed while the bar shows. On that day's build,
  every other shape draws its first screen in under 0.31 s, before
  that Back (the list shape's 347 ms, below, is from the build before
  that day's). If a build draws a shape's first screen before its
  Back, at either of the two times, that run is void, not passed, and
  comes back to ux-designer for an earlier time or a heavier shape.
  On Android, each Back on a stress shape is made in each of the three
  ways the platform gives: the Back key, the navigation bar's Back,
  and the app bar's Back. Then, as further runs, on each stress shape:
  - in each of the three ways, two Backs about 0.3 s apart, the first
    about 0.6 s after Open the whole message. The second comes after
    the reader has closed, so this run checks that neither Back is
    lost;
  - by the Back key, two Backs pressed together, the first about
    0.6 s after Open the whole message and the second within about
    0.03 s of the first, so that both arrive before the reader closes.
    This run checks §5.4's second Back pressed while the reader is
    still opening: the two are not merged into one. Each round is
    judged by times on the phone's uptime clock: when each of the two
    presses was sent, as the sending tool stamps that time at the
    moment it sends the press, whether or not the app ever sees the
    press; and when the reader closed.
    The round is void only when a send time is missing, the second
    press was sent after the close, or the first screen was drawn
    before the first press (as above). Otherwise it passes when the two
    presses take exactly two steps (the reader closes, then the
    conversation leaves for the chat list) and the conditions below
    hold, and it fails in every other case: fewer steps (a press was
    lost, or the two were merged into one), more steps, a reader that
    never closes, or a condition below that does not hold.
  On the desktop, the single Backs are made by Escape, at the same
  times, and each is timed from when the sending tool sent the
  Escape. The runs of two Backs are Android's: on the desktop, a
  second Escape in the conversation does what Escape does in the
  conversation, and that shows no step to observe; and its key event
  carries no time of its own.
  Each time, after the Back that closes the reader: no Back is lost;
  focus is on the row's Open the whole message; and the conversation
  is where it was. Inside the first
  turn, no frame shows the bar, and the reader closes within 1 s of
  the Back. Past the first turn, the bar goes away with the reader,
  and the reader closes within 0.15 s of the Back: time for the next
  gap between turns (§5.4) and for the frame that draws the close. A
  close that waits until the opening has finished building misses the
  0.15 s, even when it comes within 1 s of the Back. Of two Backs, the
  first closes the reader and the second acts on the conversation;
  neither is lost and they are not merged into one. The build reports,
  for each run, the time from the Back to the close and how long the
  first screen showed.
  Runs so far, on the A40 unless a run names the desktop:
  - The list shape, 2026-11-12 (REPLY 01a1cfc2): first screen drawn at
    347 ms, reader closed 0.26 s after the first screen, focus on Open
    the whole message, no bar, no Back lost.
  - Both stress shapes by the Back key, three rounds each, 2026-11-13
    (`apps/human-android/device-runs/2026-11-13-samsung-a40-back-during-opening.md`):
    every close within 0.15 s; two Backs 0.3 s apart, neither lost.
    On the same day, the list shape with a Back at 0.2 s, and the
    headings of autolinks and the reference link, each with a Back at
    0.6 s, were run too. That day's clean build drew their first
    screens in 179, 239 and 304 ms, in that order, before the Back, so
    those runs are void as
    runs of A5: they show only that an open reader closed.
  - Both stress shapes by the navigation bar's Back (two Backs 0.3 s
    apart included) and by the app bar's Back, 2026-11-14 (main
    41bb631b9, REPLY 01a1d840): closed in 62 to 118 ms, with focus on
    Open the whole message. The navigation bar's Back reaches the app
    as a key press, so it is timed from when the key press was
    delivered; the app bar's Back is timed from when the finger
    touched the screen.
  - The list shape's Back at half its first-screen time, and the two
    Backs pressed together on both stress shapes, one round each,
    2026-11-16 (main 3196cd731, the end-to-end cases of
    `tests/android-e2e/tests/long_message.rs`;
    `apps/human-android/device-runs/2026-11-16-samsung-a40-back-runs.md`).
    The list shape's Back came 90 ms after the Enter, against a first
    screen 193 ms after it, and the reader closed 166 ms after the
    Back, with focus on Open the whole message. Pressed together, the
    two Backs were 30 ms (distinct headings) and 31 ms (distinct links) apart and were both sent before the
    close, and they took exactly two steps on each shape: the reader
    closed 53 ms (distinct headings) and 33 ms (distinct links) after
    the first Back, and the conversation then left for the chat list.
    What these rounds did not judge: no screen recording was kept, so
    no frame was looked at for the bar, inside the first turn or past
    it; no case checked where the conversation was; and the
    pressed-together case does not judge focus after the closing Back,
    though its trace shows focus on Open the whole message. On
    distinct headings the reader's first render came 32 ms after the
    first Back, so both Backs most likely came before the bar could
    show. That round counts for what the pressed-together run checks,
    two Backs taken as two steps while the reader is still opening,
    and not for the bar.
  - The desktop, by Escape, on the list shape and both stress shapes: on
    each of two days, three runs, each with three rounds of each shape
    (nine rounds of each shape a day). The client was a release build
    with the trace switched on, under a virtual X server with no
    physical display (`tools/ci/with_display.sh`). The list shape's
    Escape came at half the shortest first-screen time of three opens
    without an Escape in the same run. Focus was checked after every
    round that passed, and was on the row's Open the whole message each
    time.
    - 2026-11-14 (rust-ui-dev-02, REPLY 01a1da47;
      `apps/human-desktop/runs/2026-11-14-escape-during-opening.md`), on
      a host whose load, read before and after the record's second and third
      runs, was 4.8 to 6.0 times the number of CPUs (a load of 48 to 60 on 10 CPUs; the load was not
      read for the first run): the list shape closed within 1 s in nine rounds of nine. The stress
      shapes closed within 0.15 s in fifteen of the seventeen judged
      rounds; two distinct-headings rounds failed: they closed at 192
      and 312 ms. One distinct-links round was void.
    - 2026-11-15
      (`apps/human-desktop/runs/2026-11-15-escape-during-opening.md`),
      on a host whose load ranged from below its number of CPUs to 1.7
      times that number: the list shape closed within 1 s in nine
      rounds of nine. Distinct headings closed within 0.15 s in all
      eight judged rounds (15 to 76 ms), and its other round was void.
      Distinct links was void in all nine rounds: its first screen
      (the rows handed to the window) came 391 to 497 ms after Open the
      whole message was pressed, before the Escape at 0.6 s. The two
      late closes of the day before did not happen again. This points
      to the host's load as their cause, but does not prove it.
    On the desktop, distinct links is judged past the first turn only
    by its eight rounds of 2026-11-14 that were not void, and all
    eight passed. On that day the host's load, where it was read, was
    4.8 to 6.0 times the number of CPUs, and the shape's first screen came after the
    Escape at 0.6 s. No further desktop run of distinct links is
    asked. On 2026-11-15 it opened before the bar would show at 0.5 s,
    so no Escape could reach it while the bar showed. An Escape inside
    the first turn (at most 0.4 s, §5.4) would judge only the case
    inside the first turn, which the list shape already covers. In
    seven rounds of nine, the shape's first screen came 9 to 97 ms
    after the end of the first turn, and in the other two it came
    inside the first turn. That gap is too short, and varies too much,
    to time an Escape inside it. On the desktop, distinct headings is
    the shape that is run past the first turn.
  Not run yet, and carried rather than failed: for the list shape's
  Back at half its first-screen time and the two Backs pressed
  together, a run with a screen recording, to judge the bar, and
  a check of where the conversation was after the close (the runs of
  2026-11-16, one round each, judged neither); for the two Backs
  pressed together, a judgement of focus after the closing Back (the
  pressed-together case does not judge focus, and the focus lines in
  that case's trace are not a judgement);
  Back past the first turn, and the two Backs 0.3 s apart, each as
  judged on the uptime clock since #669: neither has been run on a
  device that way (the 2026-11-16 record's "Not run here", and TM-57 in
  `tests/SECURITY-MATRIX.md`);
  the two Backs 0.3 s apart by the app bar's Back; the Pixel; and the
  release APK. On the desktop: a frame-level test that no frame shows
  the bar inside the first turn (the desktop's software renderer does
  not report when a frame is drawn, so the trace gives the time the
  rows were handed to the window, not the time a frame was drawn);
  distinct headings past the first turn on a host that is not loaded,
  which is needed before distinct headings past the first turn on the
  desktop can be called passed (on 2026-11-15, too, the host's load
  was above its number of CPUs for most of the runs); the build that
  ships, which has no trace;
  Wayland; and a screen reader during the opening. The two failed
  rounds of 2026-11-14 remain failures.
- **A6** Every row of §9's focus table whose check is A6, by keyboard
  on the desktop and TalkBack on the Pixel.
- **A7** The reader's row removed while it is open, the app sent to
  the background and back, and the window resized, as §9 says; a reader
  opened from a row cut in one mode only, switched to the other mode,
  then closed, leaves the row in the mode it was opened from, with
  focus on its Open the whole message (§5.4); and with
  more than the session's item ceiling of read, unkept messages, a new
  one arriving leaves the reader open on its message (§5.4).
- **A8** TalkBack reads a cut message's reader from its start to its
  last block by swiping forward alone, `ReaderSent` first, with the
  full date for a message from before yesterday (§8). Precondition: an accessibility
  tree that exposes the blocks that are not laid out (§9); without it,
  blocked.
- **A9** Copy, from the reader in each mode and from the row's menu of
  a cut and of a whole message, puts on the clipboard bytes equal to
  the message's `text` as the build holds it (the source Show source
  shows, but for §6's replacement mark) and nothing else, once per press, and the feedback of §5.3
  shows — a cluster drawn as one replacement mark (§6) arrives on the
  clipboard whole; on Android 13 and later the system's confirmation shows its
  preview (the clip not marked sensitive). Receiving, reading and
  opening a message write nothing to the clipboard.
- **A10** A cut message is read when its conversation is shown, and
  Keep on it keeps the whole message: after a restart the reader opens
  on all of it. A message arriving in the conversation while the reader
  is open stays unread until the reader closes (§7).
- **A11** The composer, given a draft of many lines up to the
  envelope's ceiling (pasted, and typed past six lines), grows to six
  lines at 100 % and at 200 % text, then keeps that height and scrolls
  inside itself with the caret in view; nothing panics; the message
  sent carries every character of the draft (§11 Q3).
- **A12** Four bodies, each holding one cluster of 256 code points, a
  base letter followed by 255 combining marks (U+0301), none of them a
  hidden code point a label spells as a code: **C1**, a paragraph of
  2 000 characters, the cluster followed by 1 999 basic Latin letters
  with no space or punctuation; **C2**, the same paragraph at 2 400
  characters (2 399 letters); **C3**, a message that is one
  link with a 20-character text to an `https` destination of 30
  characters whose last character is the cluster, so that its label as
  shown holds the cluster, is far under 2 000, and only the cluster
  rule can take its control away; **C4**, one line: 17 `>` markers, a
  space and the cluster, so that 17 nested block quotes pass the nesting
  bound and the body is drawn as the plain-text fallback. The cluster is
  drawn as one replacement mark, never part of it, wherever the body
  draws it: in the row (C1, C2, C4), the Chats list's subtitle (C1, C2:
  the cluster opens the line; C4: the line as written, the 17 markers,
  the space and one mark, start-window §3), the preview (C2), Show
  source (all four), the plain-text
  fallback (C4) and the reader (C2). The mark counts as one character:
  C1 is whole (A1), C2 is cut and its cut line's percentage counts the
  mark as one. C3 has no control, its text drawn inert with no mark in
  its row, and is whole, so A3 does not apply to it. Copy message
  source carries the cluster whole in each (A9). A screen reader
  reaching the mark in C1's row, C1's Chats row, C2's reader and C1's
  Show source says `ReplacedCharacter`, set apart from the text around
  it, and never the platform's own reading of U+FFFD (§6), with its
  punctuation setting at the default and at the lowest level: on the
  desktop by Orca, on the Pixel by TalkBack under §10's Android
  precondition. A view check with `ReplacedCharacter` set to a test
  string led by punctuation, ", character not shown,", gives
  "cafe" + mark + "open" the accessible text "cafe, character not
  shown, open": no space before the string, one after it. Set to
  "(character not shown)", it gives "cafe (character not shown) open":
  a space on each side. C1's source pasted into the middle of a draft shows one
  mark there at once, before Send, with no other notice, and the caret
  just after the paste; Ctrl+Z on the desktop then leaves the draft as
  it was before the paste. A base typed with 31 combining marks shows
  them, and the 32nd mark turns all of it into one mark with the caret
  after it. The message sent carries U+FFFD in place of the cluster and
  every other character, and its sent row says `ReplacedCharacter`
  there at both punctuation settings. What each screen reader says for the mark in
  the draft is recorded at both settings, whatever it is (§6's
  limit). A contact whose name holds the same cluster: the Chats row's
  title, the conversation header, the author line and the contact
  screen's name each show one mark, and a screen reader reaching each
  says `ReplacedCharacter` there, at both settings. Your card's name
  holding the same cluster: the card screen shows one mark and says
  `ReplacedCharacter`; with that name open for editing, the field's
  accessible value is its text, never `ReplacedCharacter`.

**H1** (the hypothesis of §2, unvalidated): a person given a
conversation with a long pasted log in its middle, asked to find the
message after the log and then the log's last line, does both without
backtracking. It is falsified if, in a walkthrough with a person who
did not see this note, they scroll the preview looking for the rest,
miss the cut line, or look for the next message inside the reader.

## 11. Questions, and what is left out

- **Q1 — architect-cto**: Copy of a message's raw source (§5.3) is an
  action the client did not have. Is it allowed, on a cut message only
  or on every message? **Ruled** (REPLY 01a1a89e-9df5): on every
  message, under the conditions §5.3 lists; whether the clip is marked
  sensitive was left to this note (§5.3: it is not).
- **Q2 — architect-cto**: whether the bound is a contract's or the
  renderer's. **Ruled** (same reply): the contract's, in HUMAN-CHAT.md's
  Bounds bullet beside nesting and tables, with §6's figures and
  conditions, the plain-text fallback and Show source cut by §4.1's
  rule over source lines; architect-cto writes the amendment on their
  branch, and it corrects their earlier DECISION 01a1a899 to
  rust-ui-dev (a line-box cap with paged source), so both read this
  rule. The ruling took the first figures, 2 400 and 48; §6 lowered
  them to 2 000 and 40 after it, and architect-cto was told (INFO
  01a1a8a6-fc67). The amendment carrying them is on `main`.
- **Q3 — rust-ui-dev**: does the composer draw a draft at the ceiling
  without the same panic? **Answered** (#561, rust-ui-dev's j92 note):
  no, a draft of many lines panics the desktop at scale 1 and 2. What
  the person sees once it is fixed, the whole of what this note asks
  of the composer: the field grows with the draft up to six lines at
  the current text size, then keeps that height and scrolls inside
  itself, the caret kept in view; every character of the draft is
  kept and sent as today — nothing is cut, refused or
  dropped for its length below the envelope's ceiling. How the build
  bounds it is rust-ui-dev's. A long draft's other questions are not
  designed here.
- **Q4 — architect-cto** (OBSERVATION 01a1a8d3, #561 review round 9,
  F23): the contract's count, over the source text, missed what links
  and images draw. Will the count cover everything drawn, once per
  drawing, and how is one control's label kept under the ceiling beside
  the rule that it shows the full destination? **Ruled** (REPLY
  01a1a8dd-a73d; #562 at c0d2778a5, ADR-0050 rule 2 A 2026-11-04 (ii)):
  the count is of what is drawn, once per drawing; a link whose label
  would pass the figures gets no control and is drawn inert, its label
  never cut; the preview carries a control only with its whole label
  (§4.1, §6). On `main`.
- **Q5 — architect-cto** (asked of them by rust-ui-dev's measurement,
  OBSERVATION 01a1a923-4ca1): a grapheme cluster of hundreds of code
  points stops the desktop client wherever it is drawn. **Ruled**
  (DECISION 01a1a928-0d26 to rust-ui-dev; INFO 01a1a928-e1a9 to this
  note): a cluster past 32 code points is drawn as one U+FFFD in every
  place, Show source included, and counts as one. HUMAN-CHAT.md's "raw
  source viewable" is then met for such a cluster by Copy message
  source, which carries it byte for byte, and not by Show source; the
  contract's text says so (HUMAN-CHAT.md, on `main` since #563). How the mark looks is
  this note's (§6).
- **Q6 — architect-cto** (asked by rust-ui-dev's measurement,
  OBSERVATION 01a1b6b2-3e5e: a whole body of wide clusters is far
  taller than the figures assume). **Ruled** (Bounds ruling A
  2026-11-07, DECISION 01a1b6b7-afbe to rust-ui-dev; INFO 01a1b6b7-b4b4
  to this note): every figure uses the weighted count of §6; the
  8 000 px item extent is held by splitting each piece by its measured
  extent, never by a count (§5.1); glyphs wider than two cells are a
  known limit of the figures only (§6). The contract text is
  architect-cto's, on `main` since 0b0b11c1a.

Left out on purpose: a hint on screen for a link drawn inert (§6);
search within a message; selecting part of a
message; a "show more" in steps inside the conversation (it grows the
row back to the ceiling); opening the reader at a position other than
the start.
