# Opening with the newest rows: the conversation window — desktop and Android

Status: proposal, 2026-10-27. Its product rules are architect-cto's
REPLY 01a17bcd (§1); this note designs only what a person sees and does.

Asked by rust-ui-dev-02 (QUESTION 01a17bce, job j68, the owner's
finding P2-1 judged to hold at main f2295901): at start the client
loads and decodes every stored row — pending, unread, kept, unread
cards, all contacts (`crates/human/app-core/src/listing.rs`,
`list_all`) — and a trusted peer's unread backlog, up to 48 KiB a row
with no lifetime count, can exhaust memory before the app is usable.
The fix is a bounded window: the newest rows up to a row and byte
budget, the rest left in the store until fetched. The four questions
asked were: the window's order and grain; what the person sees at its
edge; what opening a conversation does when unread rows lie beyond
it; and whether contacts and proposals ride the same window.

A provisional answer went to rust-ui-dev-02 as REPLY 01a17bd0; this
note is the binding one once reviewed, and where they differ the note
wins.

Revised for rust-ui-dev-02's four further questions (QUESTION
01a17dc9, U1 to U4, asked while building this note): the held-row
ceiling and gaps (§5.1), the limit row judged at the bound and not a
page early (§7.1), photos loaded on demand and the one contact a
proposal names (§11, and contact-cards §5.4.1). Revised again for
rust-ui-dev-02's QUESTION 01a17e5d (U-a, U-b): the preview's bound
(§3) and the Contacts list when its read fails, with what that
withholds (§11). Revised again for rust-ui-dev-02's
QUESTION 01a180cb: what one conversation's backlog may do to another
(§3). And for its QUESTION 01a18b25 (B3's views): the progress row
at the very top, held proposals and gaps, which side of a gap
fetches, when a conversation is closed, and the Decline-only
proposal (§5, §5.1, §7.1, §10, §11). And for its QUESTION 01a18cfc
(B4): Connect closes the conversation too (§7.1, §10), and the
window's lines and rows after a card's confirmation row are in the
Accept snackbar's span (contact-cards §5.4.2). And for its QUESTION
01a18ecc (B4c): the reply line of a target not held (§5.2, §10).
Revised again for the cluster bound (HUMAN-CHAT.md Clusters,
`design/2026-11-04-long-message.md` §6): a first character past 32
code points previews as one replacement mark, no longer as the
ellipsis alone (§3, §10 item 11a). Revised again for architect-cto's
OBSERVATION 01a1f387 (the ruling of 2026-11-19 for the Stage 22
store): from the Stage 22 release the 64 endpoints of one peer are
counted for each identity, not over all identities together; §3, the §9
`NotSentEndpointLimit` row and §10 item 11b say what changes then,
and what holds until then. Revised again for rust-ui-dev-02's
QUESTION 01a26ddb (their j273) and architect-cto's ruling on it
(REPLY 01a26ddf-5339): a card a page sets aside as damaged is a
second kind of row the app cannot show, and leaves the badge once a
page finds it (§6.1, §9 `RowsNotShown`, §10 item 13b).

Owner of the design: ux-designer. The words are language-culture's:
§9 names each string, where it shows and what it must say. Built by
rust-ui-dev in `crates/human/` and the apps. The Chats list and the
conversation screen are those of `design/2026-10-16-android-look.md`
("look" below); its rules apply unchanged unless this note says
otherwise.

## 1. What is already decided

architect-cto ruled the window consistent with `RETENTION.md` and
`HUMAN-CHAT.md` (REPLY 01a17bcd) under four constraints, quoted as
the builder's message gives them:

- (a) the unread badge and notifications count every unread row, not
  the window;
- (b) pending rows are retried whatever the window;
- (c) a proposal not yet shown survives exit;
- (d) Keep, Dismiss, Cancel and Undo keep their rules in the window.

Unchanged by this note, and relied on by it:

- **Read is what it is today.** A row is read when it is held in a
  conversation that is open in an app window that has focus
  (`UiModel::conversation_viewed`): read is a retention act, never
  raised on receipt, from a notification or from a preview (look
  §5.2). The window changes which rows are held, so it changes which
  rows an open conversation reads, and nothing else: a row the window
  has not loaded is not read, keeps its stored copy and keeps its
  badge count.
- **A card proposal is read when it is shown** in an open, focused
  conversation (`Cards::proposals_viewed`), never through
  `conversation_viewed` (`crates/human/ui-model/src/model/cards.rs`).
  The window changes which proposals can be shown, nothing else.
- **A read row that is not kept lives in this session only**
  (`human-client-ui.md` §6), as does the person's own message once the
  transport accepted it. A row loaded by the window and then read
  becomes such a row. The session holds at most `SESSION_ITEM_CAP`
  (1,024) of them; past it, `UiModel::evict` drops the one that became
  session-only first, and never one an open snackbar's Undo needs
  (`crates/human/ui-model/src/model.rs`, `release` and `evict`). The
  bound is shared by every conversation. §7.1 keeps that order and
  changes only when paging may push rows past it. (`copy_gone` is a
  different bound: it withdraws Keep from a read row whose copy the
  root no longer holds, and removes nothing.)

## 2. The person's goal

Open the app and see every conversation they have, with the right
unread counts, at once and whatever a peer has sent; open one and read
what is new; go back through older messages when they want to; and
never be told something is waiting that they cannot find.

Evidence and hypotheses behind the choices below:

- *Visibility of system status* and *match between system and the
  real world* (Nielsen 1 and 2): a badge counting rows the person
  cannot reach is a status they cannot act on. This decides §3's
  grain.
- Platform convention (*consistency and standards*, Nielsen 4): the
  messaging apps a person uses on Android load older messages when the
  list reaches its top, with no button, and keep the reading position
  while they do. This decides §5.
- **Hypothesis, not evidence**: that opening at the newest rows with a
  count of the earlier unread ones (§6) serves a person returning to a
  flooded conversation better than jumping to the oldest unread, which
  is the usual messaging convention. It would be falsified by a person
  who, opening such a conversation, looks for the first unread message
  and does not find the way to it from the line; §10 says how to test
  it. The reason for taking it anyway is the case the window exists
  for: the oldest unread can be thousands of rows back, and reaching
  it means paging in both directions.

## 3. The grain: per conversation, never one budget for all

**Required.**

- **The Chats list is complete.** A conversation is listed if the
  store holds a row of it that the app can show (§6.1): pending, unread
  or kept. A conversation is also listed if the session holds read rows
  of it (look §5.2: listed while the app holds one of its messages). No budget leaves a
  conversation out. A conversation with no row the app can show,
  stored or held in the session, is not listed, as today; its
  undecodable rows are counted by §6.1's line. One exception: a
  conversation that holds at least one card a page has set aside as
  damaged, and no row that decodes other than such cards, stays
  listed for the session, because the start listed it and could not
  know that the cards are damaged (§6.1).
- **Each Chats row's last message and time are those of the newest
  message the conversation has, held in the session or stored**. It
  is the newer of two rows: the newest row the session holds (a message
  read or sent and accepted this session, which has no stored copy),
  and the newest stored row the app can show (§6.1); when that row is
  a card a page later sets aside, the preview and time from the
  start's summary stay for the session (§6.1, §12). That is look §5.2's rule, "the last
  message the conversation holds in this session, received or sent",
  extended to the rows the window has not loaded; it holds unchanged
  otherwise, above all that showing a preview never reads a message.
- **The preview text is bounded** (rust-ui-dev-02's QUESTION
  01a17e5d, U-a). The text is look §5.2's: the first line, with
  markdown marks removed, and a link showing its text. It is computed
  first and then cut, so a cut never leaves half a mark showing. It
  holds at most 160 characters as a person counts them (grapheme
  clusters) and at most 1 KiB of UTF-8, whichever comes first, cut
  only between two whole characters. A cut text ends in an ellipsis
  at its logical end, even when the row has room for more, so it never
  passes for the whole first line. The ellipsis is added after the cut
  and counts in neither bound. The text is counted as it is drawn: a
  character of more than 32 code points (a base with hundreds of
  combining marks) is drawn as one replacement mark and counts as one
  (`design/2026-11-04-long-message.md` §6), so no drawn character is
  near 1 KiB on its own and the preview is never the ellipsis alone. A
  body drawn as the plain-text fallback (past a nesting or table bound)
  previews its first non-blank source line with the white space
  before and after it removed, its markdown marks included. Rows the window holds and rows it
  does not are cut the same way, so a preview does not change when its
  row loads. The row's accessible description (look §9,
  `ConversationDescription`) carries the same cut text, each U+FFFD in
  it spoken as `ReplacedCharacter` (long-message §6); the words go in
  after the cut, as the ellipsis does, and count in neither bound. 160 is the
  builder's proposal: it is more than a one-line subtitle shows on the
  widest Chats pane, and it is short enough to keep the start bounded.
  It is accepted on that reasoning, unmeasured.
- **Each Chats row's unread badge counts every unread row of the
  conversation in the store** (a), loaded or not, with §6.1's
  exception for rows the app cannot show. Card proposals count in it:
  contact-cards §5.4.5 says so; the badge counts message items only
  today (`UiModel::conversations`), so this is a change for the
  builder.
- **A Chats row needs a summary, not the conversation's rows.** The
  rows of a conversation are loaded when it is opened, its newest rows
  up to the row and byte budget; a closed conversation needs none of
  its stored rows in memory, only its summary (a preview line, a time,
  a count), and whether the builder keeps them a while is its choice
  (below), which the person cannot tell. Starting the app loads summaries and the pending rows, and
  no conversation's window. One conversation's backlog never pushes
  another conversation's stored rows out of the list, its badge or
  its preview: the held-row ceiling may release another conversation's
  held stored rows (§5.1), and they come back when the person reaches
  them, nothing of them lost (rust-ui-dev-02's QUESTION 01a180cb, which
  read this sentence so). Read rows that have no stored copy are the
  session bound's, not this rule's: past it another conversation's read
  rows are dropped for good, which can change its preview or take it
  off Chats (§7.1): when paging after the person's choice, when a
  conversation is opened near the bound (§7.1, §12), and when rows
  arriving in the open conversation are read as they come (§1), as
  today.
  The session bound on read rows is shared (§1), and paging may push
  another conversation's read rows past it only by the person's
  choice (§7.1).
- **The number of conversations is bounded, and the person sees
  nothing at the bound from a peer.** A direct conversation is keyed by the remote
  EndpointId (`human-client-ui.md` §4), which the sending peer asserts;
  no conforming profile speaks from more than 64 endpoints
  (`architecture/contracts/ENDPOINTS.md`), and architect-cto rules that
  an inbound from a peer's 65th distinct source endpoint is treated as
  a malformed envelope: nothing stored, nothing shown, counted
  (REPLY 01a17be2, Q3; the rule is theirs to write into `HUMAN-CHAT.md`
  and `RETENTION.md` with j68's record). So the summaries held are
  bounded by the trust list times 64 until the Stage 22 release, and
  from that release, where the 64 are counted for each identity (below), by the trust
  list times 64 times the number of identities held. Nothing is designed for an inbound at the
  bound.
- **The person's own send at the bound has words of its own**
  (rust-ui-dev-02's QUESTION 01a17e74). architect-cto ruled (A2) that
  the person's own direct send counts toward the same 64: a send that
  would open a 65th endpoint of one peer is refused before its pending
  row is written, and shown as any refused send is (Not sent, with
  the reason). The 64 are what the store holds for that peer
  (`HUMAN-CHAT.md`, `STATE.md`): the endpoints of its conversations
  together with the routes kept under contacts, an endpoint forgotten
  only when both are gone. Until the Stage 22 release they are counted
  over all local identities together. From that release they are counted for
  each identity alone, over its own conversations and the routes under
  its own contacts (`HUMAN-CHAT.md` §Consumers and `human-client-ui.md`
  §13, A 2026-11-19, ADR-0061 decisions 4 and 9): the send is refused
  only when the identity it speaks as holds the 64, and a send of one
  identity is never refused for what only another identity holds,
  since the first identity's screens may not show what only another
  identity holds. Under either count the identity in
  front may have fewer than 64 conversations with that peer, or none
  (some of the 64 may be routes kept only under contacts, and before
  the release some may be another identity's), so the reason must not
  send the person to conversations that are not there, or that belong
  to another identity; from the release, it also does not count, name
  or point to anything of another identity (ADR-0061: the client never
  leads a person to act as one identity while believing they act as
  another). The reason is not
  `NotConfigured`'s "This route or channel is not configured here",
  which points at a setting, and no setting changes the bound
  (*help users recognize, diagnose and recover from errors*, Nielsen
  9). Since a conforming peer speaks from at most 64 endpoints, a
  65th typed one may well be mistyped, so the reason may suggest
  checking the route, without blaming the person. Its key is `NotSentEndpointLimit` (§9). Nothing
  else differs from any refused send: focus and the composer's
  contents stay as that rule leaves them.
- Every notification counts as (a) says; a notification is raised on
  receipt, which the window does not change.
- **Every pending row is held, whatever the window**, so a failed
  send's Retry and Cancel stay reachable, and it shows in its
  conversation in its place. Pending rows have no count ceiling, but
  only the person's own Send, Share or Undo of a Cancel makes one; no
  peer can (rust-ui-dev-02, REPLY 01a17bd8, read at main f2295901).
  Whether a ceiling belongs here is §13 Q1.

**Rejected: one global budget**, newest first across all
conversations. A peer flooding one conversation would push every
other conversation's rows out of the window: those conversations would
vanish from Chats, or show a badge with nothing behind it.

**The builder's**: the budget figures; how a summary and a window are
held in memory, and whether a closed conversation's window is dropped
at once or kept for a while (it must be reloadable, and the person
sees no difference). One condition: if opening a conversation can take long enough for a
person to notice (more than about 100 ms on the Pixel 9a with a full
budget), say so and I add a loading state to this note; none is
designed now.

## 4. Opening a conversation

- It opens at its newest row, as today.
- The loaded rows are read under §1's rule. Unread rows beyond the
  window stay unread.
- If unread rows remain beyond the window, the line of §6 shows.

## 5. The edge: earlier rows load at the top

**The top edge** is the `EarlierUnread` line when it shows (§6),
otherwise the oldest loaded row.

**Trigger.** While the store holds rows of the conversation that the
app can show (§6.1) and that are older than the oldest loaded row, the
next page of older rows is fetched when the top edge:

- scrolls into view (a scroll, a fling, a drag of the scroll bar on
  the desktop), or
- receives focus moved by the person (Tab, Shift+Tab or the arrow keys
  on the desktop, TalkBack's swipe, switch access).

At the session bound, the limit row of §7.1 shows in place of a
fetch, where §7.1 asks (not when the rows still to load hold no unread
row). Focus the app places (§7) triggers nothing, and no page is requested
while one is in flight. A page is requested once each time the top edge is reached: focus or
the view must leave the top edge and come back before the next page is
fetched, except that a page arriving below a focused line (below) makes
its rows reachable by moving focus down, without reaching the top edge
again.

The second trigger is the non-gesture equivalent of the first: a
person who never scrolls reaches the top by moving focus, and the
older rows load. No button, and so no new control and no new label for
one.

**While it loads.** A progress row shows above the oldest loaded row:
an indeterminate circular progress indicator (Material), centred, with
`EarlierLoading` as its accessible name. It is not focusable and is
not announced. It shows only if the page has not arrived within
250 ms, so a fast load does not flicker. **At the very top** (rust-ui-dev-02's
QUESTION 01a18b25, U1): while the view is at its very top, each row of
the top edge (the progress row, the failure row, the limit row) shows
in view when it appears, so the person sees it; and each time one
appears, is replaced by another (a failure in the progress row's
place, the progress row in Try again's) or goes, what is below it
moves by the change in height, once each time and without animation,
and focus stays on its item. A pressed failure or limit row stays
where it is until one of the three outcomes "When it fails" gives
(below), so pressing never moves the view twice.
One case keeps the person's place instead: when the page arrives with
no `EarlierUnread` line, the page's rows take the place the top edge's
row leaves, whichever row it was, so the oldest row the person was
looking at does not move back. With the line, which no message row
goes above, the line moves back up when the top edge's row goes. If
the top edge is reached by focus with the view elsewhere, the row
shows where it stands and the view does not move to it.

**When it arrives.** The page's rows are added in their order between
the `EarlierUnread` line, when it shows, and the row that was oldest:
the line stays at the very top. **Neither the scroll position nor
focus moves**: the row the person was looking at, or the item that has
focus, stays where it was on screen. With no line, the new rows lie
above the person's position and are reached by scrolling or moving
focus up; the new oldest row is then the top edge. With focus on the
line, the new rows lie below it in reading order and are reached by
moving focus down; the line remains the top edge. The loaded rows are
read under §1's rule.

**When the store holds nothing older that the app can show**, nothing
is shown at the top:
no "start of the conversation" marker. Read rows that were not kept
are gone after a restart, so such a marker would claim a beginning
that is not one.

**When it fails** (the store refuses the read): the progress row, if
shown, is replaced by a failure row: `EarlierLoadFailed`, then a Try
again button (`TryAgain`, which exists). The failure is announced once,
politely (`EarlierLoadFailed`). Scrolling or moving focus to the top
again does not retry by itself; Try again does, and the row becomes the
progress row again (subject to the 250 ms rule). Closing and reopening
the conversation also starts over. **A pressed row**, wherever a
failure or limit row stands (the top edge, either side of a gap): its
button, once pressed, does nothing more while its read is in flight,
so no second read starts, and the row stays where it is until one of
three outcomes. The progress row takes its place (after 250 ms), or
the page arrives: focus, if it was on the row's button, goes to the
item just below the row, as app-placed focus (§7). Or the read fails
before either: a limit row becomes the failure row, focus moving from
its button to Try again; a failure row stays as it is, Try again live
again and keeping focus; and `EarlierLoadFailed` is announced once for
each failure, a repeated one included. The announcement is checked on the desktop now and is a
blocked precondition on Android (§7).

**A new message arriving** while the person is up in the history
behaves as today; the window does not change it.

### 5.1 The held-row ceiling: rows released, never lost

Asked by rust-ui-dev-02 (QUESTION 01a17dc9, U1). The stored rows the
app holds in memory (unread and kept rows, which keep their stored
copy) need a ceiling of their own beside the session bound of §7.1,
across every conversation's window; the figure is the builder's (about
1,024). Two cases reach it: paging up through many kept rows, and a
flood arriving in the open conversation while its app window has no
focus, so that nothing is read (§1).

**Required.**

- **At the ceiling, held stored rows are released**: the app stops
  holding them and they stay in the store unchanged. An unread row
  stays unread (a row not held is not read, §1) and keeps its badge
  count; a kept row stays kept. Nothing is announced and nothing asks.
- **Rejected: the limit row here** (U1's option (b)). The limit row
  exists because what the session bound drops cannot come back, and
  its text says so (§7.1, `EarlierAtLimit`); a released row comes back
  when the person reaches it, so the text would be false and the choice
  would be no choice.
- **What is released first**: the rows of conversations that are not
  open (§3 lets the builder keep a closed conversation's window; the
  person sees none of it). Then the open conversation's held stored
  rows farthest from the person's place: the item that has focus, if
  the person moved focus there, else the item at the middle of the
  view; distance is counted in items along the conversation.
- **Never released**: a pending row (§3), the conversation's newest row,
  the focused item, a row any part of which is in view, and a row an
  open snackbar's Undo needs. A session-only row has no stored copy, so
  this ceiling never touches it; the session bound (§7.1) is the only
  rule that drops one. The figure is the builder's on one condition: it
  is larger than the rows one view shows at the smallest text size on
  the largest window, so that what is never released always fits.

**Where released rows go.** Released rows at the top end move the top
edge down: §5 loads them again as older rows, and an unread one among
them is counted by `EarlierUnread` (§6). Released rows anywhere else
leave a **gap**: rows still held on both sides, with stored rows
between them that the app does not hold. Since the newest row is never
released, a gap always has a held row below it, and the conversation
has no bottom edge.

A card proposal the app holds is a held row like any other (§11),
wherever it stands in time: a gap is bounded by the nearest held rows
of either kind, so a held proposal inside a run of released rows
splits it into two gaps, each with its own sides and its own
`EarlierUnread` line, and nothing is shown out of its order. A
proposal has no focus stop of its own (contact-cards §5.4.4), so where
it bounds a gap, "the row" in this section and in §7's targets means
its first control in reading order, and focus moved by the person onto
any of its controls counts as reaching that side. At the
top edge, the marks of §5 and §6 (failure, limit, progress,
`EarlierUnread`) stand above everything held, proposals included
(QUESTION 01a18b25, U2).

A gap behaves as the top edge does (§5), from either side, with
nothing new for the person to learn:

- **Trigger**: the row just above the gap or the row just below it
  scrolls into view, or receives focus moved by the person. The gap's
  rows nearest that side are fetched, a page at a time, once each time
  that side is reached; no page of a gap is requested while another
  page of the same gap is in flight. When both sides are in view or
  reached together, the side the person reached first fetches first:
  moving up (scrolling up, or focus moving up), the lower side; moving
  down, the upper side; with no movement (opening, or a page's arrival
  bringing a gap into view), the lower side. This agrees with focus
  moved onto a gap's line fetching from below (below).
  A side still in view when the other side's page arrives counts as
  reached again, so a gap wholly in view fills page by page without
  the person moving (QUESTION 01a18b25, U3).
- **While it loads, when it fails, at the session bound**: §5's
  progress row, §5's failure row with Try again, and §7.1's limit row
  (where §7.1 asks) show in the gap, on the side that fetched. The upper side's row
  shows directly below the row above the gap. The lower side's row
  shows directly above the gap's `EarlierUnread` line (below), or, when
  there is no line, directly above the row below the gap, as at the top
  edge.
- **When rows arrive**: they are added at their place in the gap.
  Neither the scroll position nor focus moves, as in §5. A gap whose
  rows have all loaded is gone; nothing marks where it was.
- **Unread rows in a gap**: an `EarlierUnread` line stands in the gap,
  directly above the held row below it, with the count of the gap's
  unread rows. It is §6's line in every respect, and the rows it counts
  are always above it: rows fetched from below the gap are added
  between the line and the row below it, rows fetched from above are
  added above the line. Focus moved onto the line by the person
  fetches from below, as at the top edge.

A gap is not a `ReadNotShown` run: a run's rows cannot come back
(§7.1); a gap's rows are stored and come back when it is reached.

### 5.2 A reply whose target is not held

Asked by rust-ui-dev-02 (QUESTION 01a18ecc, B4c). A reply shows a
reply line (`design/2026-10-16-android-look.md` §5): `ReplyPresent`
("In reply to an earlier message") or `ReplyUnavailable` ("In reply to
a message not shown here"), the neutral placeholder of
`human-client-ui.md` §15. The listed mode held every row, so a target
in the conversation was always held. The window does not, and a target
can now be in the conversation without being held: released by the
ceiling (§5.1), or older than what is loaded.

**Required: the line says whether the person can reach the target**,
not whether the app holds its row. The person reads `ReplyPresent`
as "scroll up and it is there" and `ReplyUnavailable` as "it is not in
this conversation".

Here a held target is one the app holds and shows: a row hidden by a
Dismiss whose snackbar is still open stays in memory for its Undo
(§5.1) but is not shown and cannot be reached, so it counts as neither
held nor stored until it comes back: by its Undo, or by a stored copy
of it arriving, which shows it again and closes the snackbar
(message-swipe §8).

- `ReplyPresent` when the target is held, or is not held but is
  stored in this conversation, unread or kept, as a row the app can
  show (§6.1), since paging up brings it back (§5, §5.1). A pending
  target is always held (§3). A stored row of the same id in another
  conversation, or one the app cannot show, cannot be paged to, and
  counts as not stored.
- `ReplyUnavailable` while the target is hidden by a Dismiss whose
  snackbar is open; the snackbar's Undo, or a stored copy of the
  target arriving, puts the row back and the line back to
  `ReplyPresent`.
- `ReplyUnavailable` when the target is neither held nor stored:
  dismissed once its snackbar has closed (message-swipe §5), dropped by the session bound (§7.1),
  read and not kept in an earlier session, or never received.
- Nothing fetches the target to decide this beyond asking the store
  whether it holds the target (never the transport, `human-client-ui.md` §15),
  and the line has no
  action, as today. When the answer changes (the target loads, or
  leaves the store), the line's text changes in place. Nothing is
  announced, and focus does not move.

**Until the store can be asked by message id** (it cannot on main: its
rows are indexed by conversation and time, so rust-ui-dev-02's REPLY
01a18ece places the index, the window read and the model's answers in
a job of its own; the store's schema is architect-cto's to place),
the build shows `ReplyUnavailable` for every target not held. That
`ReplyUnavailable` is true but less useful: a reply to a stored message far up reads as
though the message were gone. While a reply stays on screen and its
target is released, its line changes from `ReplyPresent` to
`ReplyUnavailable`; it changes back when the target loads again.
Accepted for B4c, and §10 item 17 (b) is blocked on that job.

## 6. Unread rows beyond the window

While the conversation is open and the store holds unread rows of it
older than the oldest loaded row, a line shows at the top of the loaded
rows, above the oldest one and below the progress or failure row:
`EarlierUnread`, with the count of those rows (messages and card
proposals together, as the badge counts both, §3). Unread rows in a
gap are not among them: the gap's own line counts those (§5.1).

- It is text, not a control. It is focusable so that TalkBack and the
  keyboard can reach it; as the top edge, focus moved onto it by the
  person triggers the load of §5.
- Its count follows the store: as pages load and their unread rows
  are read, the count goes down. At zero the line goes.
- **It agrees with the conversation's badge on Chats while the app's
  window has focus**, when every loaded unread row has been read; where
  gaps hold unread rows (§5.1), it is this line and each gap's line
  together that agree with the badge. While
  the app's window does not have focus, loaded rows stay unread (§1), so the
  badge counts them and the line does not: the line counts only what
  has not been loaded, the badge every unread row.
- It is not announced: opening a conversation announces nothing today
  (`crates/human/ui-slint/README.md`), and this note adds no
  announcement. A screen-reader user meets it as the first item when
  they move focus to the top.
- It does not show when every unread row fits in the window, which is
  the ordinary case; nothing changes then.

### 6.1 Unread rows the app cannot show

**The rule: a row the app cannot show is never in a badge once the
start or a page has found that it cannot be shown.** Two kinds of row
cannot be shown, and each is found at a different moment:

- **A row that does not decode** (a kind or form this build does not
  read). The start finds it: such a row never becomes an item, so no
  load shows it and no view reads it (`facade.rs`,
  `Start::undecodable_unread`; `model_side.rs`, `hidden_rows`).
  Neither the line nor the conversation's badge counts it, as today's
  badge does not: (a) means every unread row this build can decode,
  except the cards a page has set aside this session (below), and the
  hidden-rows count is the surface for the rest (architect-cto, REPLY
  01a17be2, Q4).
- **A card a page sets aside as damaged**: a received card whose
  contact rows the store refuses as corrupt (a route whose recorded
  key differs from the card's, or another damaged row of its contact;
  `listing.rs`, `page`). Only damage to the store makes one
  (STATE.md). The start cannot know it: its counts come from the
  store's index by kind, with no mark of the damage (architect-cto,
  REPLY 01a26ddf-5339). So at the start it is counted in its
  conversation's badge and on the `EarlierUnread` line as any unread
  card is. **The page that sets it aside** takes it out of both, and
  `hidden_rows` counts it, for the rest of the session: no later
  listing of the conversation summaries (the arrival bullet below)
  and no later fetch of a page makes a badge count it again or makes
  `hidden_rows` stop counting it. The page shows no item for it; nothing else changes in
  the conversation, and nothing is announced. It stays stored and
  unread: never shown, it is never read, and it is removed only by
  the identity's Remove or by a store discard (RETENTION.md; the
  same ruling).
  - **The session** is the app's process. A window remade over a
    running process is the same session, and the card stays out of
    the badge; after the process ends (quit, or killed in the
    background), the next start counts it in the badge again until
    the page that holds it is fetched again. That is a designed
    consequence of keeping no stored mark, not a defect.
  - **Each card counts once.** A page that holds two such cards takes
    two out of the badge and the line, and `hidden_rows` counts both.
    Fetching again a page that holds a card already taken out (after
    a release under §5.1, or after closing and reopening the
    conversation) changes no count.
  - **A card that arrives while the app runs** is not in the badge
    at first: the store commits it unread, the app reports it only
    as the problem `UnreadNotListed` (`facade.rs`), and the model is
    not told of the arrival. The card enters its conversation's
    badge the next time the app lists the conversation summaries
    (the client's `UnreadInStore` event starts that listing, which
    counts rows by kind), or at the next start. From then on, this
    section holds for it (rust-ui-dev-02, REPLY 01a26de7-55c5, found
    by reading the code, not by running it).
  - **Its conversation stays on Chats for the session**, even when
    the card is its only row: the start listed it, and it is listed
    again at every start, so taking the conversation off Chats after
    it was opened would make the same conversation come and go
    between sessions, and would need an answer for the wide layout,
    where the conversation is never closed. Its badge reads 0
    once the page that sets the card aside is fetched; its preview
    and time stay those of the summary the start read (§12). Because
    the conversation stays listed, returning from it to Chats is the
    same as returning from any listed conversation: keeping it listed
    adds no focus case to §7. Focus goes to the conversation's row on
    Chats, as look §5's "Back to Chats" rule says.
    Opened, a direct conversation with no other row shows contact
    cards' empty-conversation offer (`ShareCardOffer`,
    `design/2026-10-21-contact-cards.md` §5.3), as any direct
    conversation with no item does. A card is sent to one peer only,
    so no channel conversation holds one.

So the line reaches zero, and goes, once every unread row the app can
show is loaded. When the line's last row is such a card, the line
goes with the page that sets the card aside, although that page adds
no item; focus then moves as §7's row for the line's count reaching
zero says.

architect-cto's condition: the hidden count stays reachable when the
badge and the line read zero. Today only the command-line client
shows it (`apps/human-cli`); the desktop and Android apps show it
nowhere. A conversation can hold only such rows, which gives it no
Chats row to open, and a row can lack an origin the app can attribute
to any conversation (`listing.rs`, `inbound`), so the count is not
shown inside a conversation. Required: while
`ModelSide::hidden_rows` is above zero, the Chats list ends with a
line, `RowsNotShown`, with that count. The count is every stored row
that does not decode, not only unread ones: the person's own pending
sends and kept rows too (`hidden_rows` is `hidden_unread` plus
`hidden_other`), and, for the session, every card a page has set
aside as damaged. It is text, not a control,
focusable, not announced, and styled as the `EarlierUnread` line
(§8). It says that these items are still stored and that the app
cannot show them; it names neither cause, since one line counts
both, and claims nothing about who sent them or why. The
command-line client prints a count of the same kind for its own run
(`apps/human-cli`, `verbs.rs`, its `undisplayable` field, read from
`hidden_rows`). That run counts a set-aside card only if it fetches
the page that holds the card, and its `status` fetches no page. So
after a page has set cards aside, the app's line is higher than a
`status` run's count by the number of those cards. No per-conversation count is needed.

## 7. Focus

Every case where focus can be on something the window removes or
replaces, with its target and check. Look's rules for the conversation
screen hold for every other case.

| Focus was on | It disappears when | Focus goes to | Check |
|---|---|---|---|
| any row, or the `EarlierUnread` line | a page is added above it or below the line | stays where it was; nothing moves | §10 items 4 and 5 |
| the `EarlierUnread` line or the oldest row, at the view's very top | a row of the top edge appears above it, is replaced, or goes (§5, "At the very top") | stays on it; it moves with each change in height, except that with no line the oldest row stays put when the page arrives | §10 items 3b and 12 |
| the row just above a gap, or any row above it | a page of the gap is added below it, from the gap's upper side (§5.1) | stays where it was; nothing moves | §10 item 14 |
| the `EarlierUnread` line, at the top or in a gap (§5.1) | its count reaches zero | the row that was just below the line, as app-placed focus (no fetch, §5) | §10 items 6 and 14 |
| the failure row's Try again | it is pressed and the row becomes the progress row, or the page arrives (if the read fails first, the row stays and focus stays on Try again, §5 "A pressed row") | the item that was just below the failure row, as app-placed focus: at the top edge the line, else the oldest loaded row; in a gap, for the upper side's row, the lower side's row if it shows, else the gap's line, else the row below the gap, and for the lower side's row, the gap's line, else the row below the gap (§5.1) | §10 items 7, 12 and 14 |
| the limit row's `EarlierShowAnyway` | it is pressed and the row becomes the progress row, or the page arrives (if the read fails first, the failure row takes its place and focus goes to its Try again, §5 "A pressed row") | the item that was just below the limit row, as app-placed focus, at the top edge or in a gap as for Try again | §10 items 12 and 14 |
| a row of the open conversation | the session bound drops it | cannot happen: the focused row is never dropped (§7.1) | §10 item 12 |
| a row of the open conversation | the held-row ceiling releases it | cannot happen: the focused item is never released (§5.1) | §10 item 14 |
| a `ReadNotShown` line | a new drop adds to its count | stays on the line, whose count changes | §10 item 12 |
| the Contacts failure row's Try again (§11) | it is pressed and the row goes | the Contacts page title, as app-placed focus | §10 item 11 |
| the Contacts page title, placed there by Try again | the read answers | success: the first contact row, else `ContactsEmpty`; failure: the new failure row's Try again | §10 item 11 |

### 7.1 The session bound while a conversation is open

The bound and its order stay as today (§1): it is shared by every
conversation, and past it the row that became session-only first is
dropped, never one an open Undo needs. Paging up through a flood reads
each page as it loads, so it fills the bound; past it, today's order
drops first the read rows of other conversations that were read
earlier (a conversation listed only because of such a row leaves
Chats, look §5.2), then the open conversation's newest rows, which
were read first on opening. Those rows have no stored copy: they are
gone for good. No order avoids losing something read; what this note
requires is that **paging never drops a read row on its own**.

**Required.**

- When the session already holds as many session-only rows as the
  bound allows, so that the next row read would drop one, no page is
  fetched by scrolling or focus, unless the rows still to load on that
  side hold no unread row: older than the top edge with no
  `EarlierUnread` line at the top, or a gap with no line of its own
  (§5.1, §6). Such a page makes no row session-only and drops
  nothing, so it is fetched as below the bound. Below that, a page brings at most as
  many rows as can become session-only without dropping one, so near
  the bound a page may be shorter than the builder's page size; a kept
  row in it does not count, since it keeps its stored copy. (Asked by
  rust-ui-dev-02, QUESTION 01a17dc9, U4: judging the bound by a full
  page, which shows the limit row up to a page early, is rejected: it
  would ask the person to accept a loss that would not happen, and
  hold back rows they could see without one.) The top edge, or the side
  of a gap that fetched (§5.1), shows instead a **limit row**:
  `EarlierAtLimit`, then a button,
  `EarlierShowAnyway`. The text says, before anything is committed,
  that showing more messages removes from the screen the messages
  read or sent first in this session, here and in other conversations, that
  they cannot come back, and that a message the person keeps stays.
  Nothing is dropped while the row only shows.
- Pressing `EarlierShowAnyway` fetches the next page; the bound drops
  rows in today's order. From then until the conversation is closed,
  paging is automatic again (§5) and drops as it needs: the person
  chose that once for this opening. Closing and reopening the
  conversation asks again. The conversation is closed when the person
  leaves it for Chats (narrow layout), for another conversation, or
  for one of these pages shown in its place, by whatever route (the
  Chats screen's menu, the identity switch, Share): Trust, Peers,
  Contacts, Your identities, Your card, and onboarding's Connect
  (add-a-peer §5.1; QUESTION 01a18cfc, Q1); coming back asks
  again, since a choice about losing rows is asked again rather than
  assumed (QUESTION 01a18b25, U5). It is not closed by a page opened
  from inside it and left with Back (its Details, a contact page
  reached from one of its proposals), nor by its app window losing
  focus or the app going to the background: it is still the open
  conversation, only not read meanwhile (§1). Whether its held rows are kept meanwhile
  is the builder's (§3); the person sees no difference.
- The unread rows not loaded stay unread and stored: the badge and
  `EarlierUnread` stay true, and they can be read later (after other
  read rows leave the session, or after a restart).
- Wherever rows of the open conversation were dropped, a line stands
  in their place: `ReadNotShown`, with the count dropped there, one
  line for each run of consecutive dropped rows. Today's order does not
  drop them as one block: rows read in one batch, messages that
  arrived while the conversation was open and kept rows (never
  dropped) can leave several runs, with remaining rows between them.
  A run that reaches the top edge has its line below the top edge's
  items; paging past it brings rows older than the run. It looks and behaves as the
  `EarlierUnread` line (§8): text, focusable, not announced. The rows
  it stands for have no stored copy and cannot be loaded again.
- Rows of other conversations are dropped as today, with nothing said
  in them; their summaries follow §3.
- **Opening a conversation is not covered by the limit row.** It reads
  its window at once (§4), as today, and near the bound that can drop
  other conversations' read rows, and a conversation listed only
  because of one leaves Chats, with nothing said, as today. This note
  changes that only for paging; asking before opening is left out
  (§12).
- The focused row is never dropped while focused; if today's order
  reaches it, the next row in that order is dropped instead.

## 8. Accessibility

- **Reading order** at the top of a conversation: the failure row
  (`EarlierLoadFailed`, then Try again), the limit row
  (`EarlierAtLimit`, then `EarlierShowAnyway`), or nothing (the
  progress row is not focusable); then `EarlierUnread` when shown; then
  the loaded rows. A `ReadNotShown` line is read where it stands. In a
  gap (§5.1), top to bottom: the row above the gap, the upper side's
  failure or limit row, the lower side's failure or limit row, the
  gap's `EarlierUnread` line when shown, the row below the gap. On
  Chats, `RowsNotShown` is read after the last conversation.
- **Look**: the `EarlierUnread`, `ReadNotShown` and `RowsNotShown`
  lines are styled
  as the day separator (look §6): centred, body small,
  `on-surface-variant`, one item each for a screen reader. The
  failure row is centred: `EarlierLoadFailed` in body medium in
  `error`, and under it a Material text button, Try again. The
  progress row is the indicator alone, 24 dp, centred, with 8 dp
  above and below. The limit row is laid out as the failure row:
  `EarlierAtLimit` in body medium in `on-surface-variant`, and under
  it a Material text button, `EarlierShowAnyway`.
- **Every gesture has a non-gesture equivalent**: §5's focus trigger.
- **Reduced motion**: the progress indicator follows the platform's
  setting as Material's does; no row animates in.
- **Text size**: at the largest font and display size, the
  `EarlierUnread` line and the failure row wrap and are never cut;
  the Try again target is at least 48 by 48 dp.
- **Contrast**: everything here sits on the conversation's background,
  `surface`, except `RowsNotShown`, which sits on Chats' background:
  `surface`, or `surface-container` in the wide-screen pane. Each pair
  is one look §3 already holds:

  | Mark | Pair | Needs | Dark | Light |
  |---|---|---|---|---|
  | `EarlierUnread`, `ReadNotShown`, `RowsNotShown`, `EarlierAtLimit` | `on-surface-variant` on `surface` | 4.5 | 9.9 | 7.6 |
  | `RowsNotShown` in the wide-screen pane | `on-surface-variant` on `surface-container` | 4.5 | 9.2 | 7.0 |
  | `EarlierLoadFailed` | `error` on `surface` | 4.5 | 10.6 | 6.2 |
  | Try again, `EarlierShowAnyway`, their focus ring, the progress indicator | `primary` on `surface` | 4.5 (3 for the ring and indicator) | 10.8 | 6.2 |

## 9. Strings

The words are language-culture's; these say what each must do.

| Key | Proposed English | Shows | Must say |
|---|---|---|---|
| `EarlierUnread` | Unread messages and contact cards not shown yet: {count} | the line of §6, and in a gap (§5.1) | how many unread items are above, not yet shown; the count after a colon, one text for every count (below); must not say "messages" if it counts cards too, or must cover both |
| `ReadNotShownOne` (one), `ReadNotShown` (other) | one: 1 message that you read or sent is no longer shown. It cannot be shown again. other: {count} messages that you read or sent are no longer shown. They cannot be shown again. | the line of §7.1 | that messages the person already read or sent were removed from this screen and cannot come back; a plural by count; must not suggest they were deleted by anyone else |
| `RowsNotShownOne` (one), `RowsNotShown` (other) | one: 1 item is saved on this device, but InterWeave cannot show it. other: {count} items are saved on this device, but InterWeave cannot show them. | the line at the end of Chats (§6.1) | that these items (messages and contact cards: received unread, kept, or the person's own still waiting to send) are still stored and the app cannot show them; it counts two causes in one line (rows this version does not read, and received cards set aside because the stored data they need is damaged, §6.1), so it must name neither cause: not "this version", which sends the person to update for a damaged card, and not "damaged", which is false for the other rows; must not use "kept" in the sense of Keep; a plural by count; must not blame a sender or suggest tampering |
| `EarlierAtLimit` | If you choose Show more messages, InterWeave makes room for more messages by no longer showing some messages that you read or sent in this session. It begins with the ones you read or sent first, in any conversation, including this one. It never stops showing kept messages. The messages that it no longer shows cannot be shown again. | the limit row (§7.1), at the top edge or in a gap (§5.1) | before anything happens: what showing more messages removes (messages read, and the person's own once accepted, first in this session, in every conversation), that it cannot be undone, and that kept messages stay |
| `EarlierShowAnyway` | Show more messages | the limit row's button (§7.1) | the action, which the text above it qualifies |
| `EarlierLoading` | Loading more messages | the progress row's accessible name (§5), at the top edge or in a gap (§5.1); never visible text; not on Contacts, whose progress row is named `ContactsLoading` | that more rows are on their way |
| `EarlierLoadFailed` | Could not load more messages. | the failure row (§5), at the top edge or in a gap (§5.1), and its announcement | that the rows could not be read; must not suggest they are lost |
| `CardContactsUnread` | InterWeave could not read your contacts to compare this card with them, so you cannot accept it yet. To read your contacts again, choose App options on the Conversations screen, then Contacts, then Try again. | a proposal's case line while the contacts are unread (§11) | that the comparison with the person's contacts could not be made and why Accept is missing, and where to try again, by the controls' own names: the Chats screen's menu (`AppOptions`), then Contacts (`ContactsTitle`), then `TryAgain` (contact-cards §4, §11), never the conversation's own menu; must not suggest the card is unsafe or the contacts lost |
| `NamingContactsUnread` | InterWeave could not read your contacts, so you cannot add this person as a contact yet. | Details, in place of naming by hand, while the contacts are unread (§11) | that the contacts could not be read and that adding a contact waits for that; names no card; must not suggest the contacts are lost |
| `NotSentEndpointLimit` | From the Stage 22 release: You already have 64 routes of this peer, the most you can have in your conversations and contacts together, so you cannot open a new route; check that this is the route you want, or send in a conversation with this peer if you have one. (Until that release, the words built today: This device already keeps 64 routes of this peer, the limit for all its identities and contacts together, so it cannot open a new route; check that this is the route you want, or send in a conversation with this peer if you have one.) | the reason of a refused send that would open a peer's 65th endpoint (§3), after the "Not sent" that every refused send shows, which it does not repeat; the words change with the count, in the release that counts per identity, never before it | from the Stage 22 release: that the identity the send speaks as keeps at most 64 routes of one peer, over its own conversations and contacts, and already has them, so it cannot open another; that an existing conversation with that peer still works, without claiming one exists; must not mention, count or point to another identity, and with one identity held must not use the word identity (`human-client-ui.md` §4: the identity shows only where asked for until the second exists), the "you" being the identity in front, which the send control names from the second identity on; until that release, as built: this device keeps at most 64 routes of one peer, over all its identities and contacts; under either: may suggest checking the route; must not blame the person, suggest that a setting can change it, or say anything about the peer's intent |
| `ContactsLoading` | Loading your contacts | the accessible name of the Contacts list's progress row during Try again (§11); never visible text | that the contacts are being read |
| `ContactsLoadFailed` | Could not load your contacts. | the Contacts list's failure row, when the read of every contact fails (§11), and its announcement | that the contacts could not be read just now; must not suggest they are lost or that there are none |

`TryAgain` exists and is reused.

The `Earlier…` strings show in a gap too (§5.1), which the person can
reach scrolling down as well as up. A gap reached from above holds
rows later than the row the person has just read, so the texts name no
direction: "more" and "not shown yet" hold on either side of a gap and
at the top edge. The keys keep their names.

`ReadNotShown` and `RowsNotShown` have one text for a count of 1 and
one for every other count: two templates, never a word joined to a
number. Each text for 1 has a key of its own: `ReadNotShownOne` for
`ReadNotShown`, and `RowsNotShownOne` for `RowsNotShown`. Where this
specification says that either line shows 1, that line shows the text
of its own key for 1. `EarlierUnread` puts the count after a colon,
so it needs one text only. A conversation can hold card proposals as
well as messages, which is why it names both.

## 10. Acceptance

Run on the desktop and on the Pixel 9a, with a store a test fills: one
conversation "A" with more rows than the window's row budget, 10 of
them unread, followed by more unread rows than the window holds; a
second conversation "B" with two read-and-kept rows and one unread row
newer than both.
Every TalkBack check below is a blocked precondition on Android (§7);
its desktop counterpart, through Slint's accessibility tree, runs now.

1. **List complete under flood**: start the app. Chats lists A and B.
   A's badge shows A's unread count, card proposals included; B's
   shows 1; B's preview is its newest row.
2. **Preview reads nothing**: with Chats shown, restart the app. Both
   badges are unchanged (look §5.2).
3. **Opening**: open A in an app window that has focus. It opens at its newest
   row, and nothing is announced. `EarlierUnread` shows at the top of
   the loaded rows with the count of unread rows not loaded; A's badge
   on Chats equals it.
3a. **Preview of a session-only row**: open B (its unread row is read,
   its stored copy gone) and go back to Chats. B's preview and time are
   that row's, not the older kept row's. Send a message in B and let it
   be accepted: B's preview is "You: " and that message.
3b. **Placement** (§5, §5.1, §7.1, §11; QUESTION 01a18b25): with the
   view at A's very top and the next page held (a test hook), the
   progress row shows in view after 250 ms and the line and the rows
   below move down by its height; release the page: the progress row
   goes, the line moves back to the top once, and focus, if on the
   line, stays on it through both. Again with no line and focus on the
   oldest row: it moves down when the progress row shows and stays
   there when the page arrives, the page's rows above it. Again with
   the page's read failing: the failure row replaces the progress row
   in view, what is below moves by the difference in height once, and
   Try again is in view; pressing it leaves the failure row in place,
   pressing again doing nothing, until the progress row replaces it
   after 250 ms, what is below moving by the difference once; with the
   page let through within 250 ms and no line, the page's rows take the
   failure row's place and the oldest row does not move. With a held proposal standing among
   released rows, two gaps show around it, each loading on its own,
   and at the top edge every mark stands above a leading proposal.
   With a gap wholly in view and no movement, its lower side fetches
   first, then the upper, until it is full. After `EarlierShowAnyway`,
   open Contacts in the conversation's place on a wide layout and come
   back: reaching the bound asks again. While contacts are unread, a
   proposal shows one button, Decline, with nothing below it where
   Accept would stand, and a left swipe declines it; Decline, then
   Undo on its snackbar: focus is on the row's Decline.
4. **Load by scrolling, position kept**: scroll A to its top. The next
   page loads above (the progress row only if it takes longer than
   250 ms); the row that was at the top stays where it was on screen;
   `EarlierUnread`'s count drops by the unread rows in the page.
5. **Load by focus**: reopen A. Without scrolling, move focus to the
   top (Shift+Tab on the desktop; TalkBack's swipe on the phone). The
   page loads when focus reaches the `EarlierUnread` line; focus stays
   on the line, no second page loads, and the next item down is the
   oldest row of the new page. Move focus down into the page and back
   up to the line: the next page loads.
6. **Line goes at zero**: keep loading until every unread row is
   loaded. The line goes; if it had focus, focus is on the row that
   was just below it, and no page is fetched by that move. A's badge
   on Chats is 0.
7. **Failure and Try again**: make the next page's read fail (a test
   hook). The failure row shows with Try again and its text is
   announced once (the desktop's screen reader now; TalkBack blocked).
   Scrolling to the top again retries nothing. Remove the failure; Try
   again loads the page; focus, if it was on Try again, is on the item
   that was just below the failure row.
8. **Nothing at the start**: load until the store has nothing older.
   No marker shows at the top.
9. **Unloaded unread survive**: open A, read only the newest window,
   close the app. Restart: A's badge shows the unread rows that were
   never loaded.
10. **Constraints held**: a pending row that was never loaded is
    retried (b); a card proposal never loaded is listed after a
    restart (c); Keep, Dismiss, Cancel and Undo on a loaded row
    behave as their specs say (d).
11. **Contacts**: with more contacts than any budget, the Contacts list
    shows every contact, with no edge or progress row, and every
    conversation title on Chats uses its contact's name. Make the
    contacts' read fail at start (a test hook): Chats titles read as
    for a conversation under no contact; Contacts shows the failure row
    alone at the top, with Try again and no `ContactsEmpty`, and
    announces nothing on opening. Press Try again with the read held
    (a test hook): the row goes at once, focus is on the page title,
    the progress row shows after 250 ms, its accessible name
    `ContactsLoading` (the desktop's accessibility tree now; TalkBack
    blocked), and nothing else can be pressed there. Let it fail again: focus on Try again,
    `ContactsLoadFailed` announced once. Remove the failure and press
    Try again: the list shows, focus on its first row, and the titles
    on Chats take the contacts' names. With a store holding no contact,
    the same success shows `ContactsEmpty`, with focus on it. With the
    read failed, a card "Anna Rossi" arriving while a contact "Anna
    Rossi" exists shows `CardContactsUnread`, no Accept and no
    `CardSameName`, and a right swipe on it does nothing, while a left
    swipe declines it as on any proposal, and its menu and its screen
    reader actions offer Decline and no Accept; Details shows
    `NamingContactsUnread` and no naming. After Try again succeeds, the row shows
    `CardSameName` and Accept as a new contact, with nothing announced.
11a. **Preview bound** (§3): a conversation whose newest row's first
    line is 300 characters long previews its first 160 characters and
    an ellipsis, on a window wide enough to show more, and identically
    before and after the row loads. A first line that holds a link
    across the 160th character shows the link's text, never its
    syntax. A first line of combining marks or emoji sequences is cut
    between whole characters, within 1 KiB; one whose first character
    is a base with 600 combining marks previews as one replacement mark
    followed by the rest of the line, never as the ellipsis alone. A first line
    under 160 characters and under 1 KiB shows whole, with no ellipsis;
    100 emoji sequences of about 25 bytes each are cut at 1 KiB, with
    the ellipsis. A 300-character
    Hebrew first line previews its first 160 characters with the
    ellipsis on the left, and one whose cut falls in a Latin word at
    the end of a Hebrew line keeps the ellipsis on the left too.
11b. **A send at the endpoint bound** (§3). Until the Stage 22
    release (a build whose store counts over all identities together): with a test store
    holding 64 endpoints of one peer, a send to a 65th endpoint of that
    peer is refused with `NotSentEndpointLimit`, nothing is pending and
    nothing is sent; a send in one of the 64 conversations goes as
    usual. Again with the 64 made of 40 conversations of the identity
    in front, 20 of another identity and 4 routes kept only under
    contacts: the same refusal and the same text, which names no
    conversation of the identity in front that is not there. Again with
    the identity in front holding no conversation with that peer, the
    64 being 60 conversations of another identity and 4 routes kept
    only under contacts: the same refusal, and its text directs the
    person to no conversation as one they have; it offers the
    conversation only as a condition ("if you have one").
    From the Stage 22 release (a build whose store counts for each
    identity; on such a build this paragraph replaces the one above, and the two
    are never checked on one build): with identity A holding 64
    endpoints of one peer, 60 in conversations and 4 as routes kept
    only under A's contacts, A's send to a 65th endpoint of that peer
    is refused with `NotSentEndpointLimit` in its release words,
    nothing is pending and nothing is sent, and the text names, counts
    and points to no other identity; A's send in one of its 60
    conversations goes as usual. Again with A's 64 all routes kept
    only under its contacts, and no conversation of A with that peer:
    the same refusal, and its text directs the person to no
    conversation as one they have; it offers the conversation only as
    a condition ("if you have one").
    Then, with identity B in front (B holds no conversation and no
    contact with that peer), B's send to that same 65th endpoint is not
    refused: its pending row is written and it is sent as any send
    is, and nothing B shows counts or names A's 64. Again on a client
    that holds A alone, at the same 64: the same refusal, and its text
    contains no word for identity.
    (Where no surface in the apps addresses a new endpoint yet, a test
    hook makes the send.)
12. **The bound while open**: with a test bound small enough to reach
    (the builder's hook), read B's unread row, then open A and page up.
    With room left for fewer session-only rows than a page holds, the
    next page loads without the limit row and brings no more rows that
    become session-only than that room (kept rows in it may be more);
    no read row is dropped. Page up again, with the session
    holding as many session-only rows as the bound allows: no page is
    fetched; the
    limit row shows with `EarlierAtLimit` and `EarlierShowAnyway`;
    nothing has been dropped (A's newest rows and B are as they were).
    Press `EarlierShowAnyway`: the page loads, focus is on the item
    that was below the limit row, B's read row goes first (B leaves
    Chats if it held nothing else), then A's rows in today's order,
    and each run of dropped rows has one `ReadNotShown` line with its
    count, where the run was. Paging goes on without asking until A is closed; reopening
    A and reaching the bound shows the limit row again. Keep a row
    before pressing: it stays. A row with an open snackbar is not
    dropped; the focused row is not dropped. With the view at A's very top and focus on
    the line when the bound is reached, the limit row shows in view,
    what is below moves down by its height once, and focus stays on the
    line; pressing `EarlierShowAnyway` leaves the limit row in place,
    pressing again doing nothing, until the progress row or the page
    replaces it. With the read made to fail within 250 ms (item 7's
    hook): the failure row takes the limit row's place, what is below
    moves by the difference in height once, focus is on its Try again,
    and `EarlierLoadFailed` is announced once; pressing Try again and
    failing again within 250 ms leaves the row, focus on Try again,
    and announces it once more. Then, on a wide window, for each page
    of §7.1's list in turn (Trust, Peers, Contacts, Your identities,
    Your card; Connect, with a test hook that shows it, since Connect
    otherwise shows only before a conversation is opened): page up to
    the limit row and press `EarlierShowAnyway`, open the page in A's
    place, and come back to A; paging up to the bound shows the limit
    row again each time. Then press `EarlierShowAnyway` at the limit
    row a single time, open A's Details and come back to A with Back,
    then open a contact page reached from one of A's proposals and
    come back to A with Back; after each return with Back, the next
    page of older rows past the bound loads without asking.
13. **An undecodable unread row**: add one to A's store, as its oldest
    row. It is not counted on the line or on A's badge; the line goes
    once every other unread row is loaded, and once the store holds
    nothing older that the app can show, paging stops (no further
    fetch at the top); with A's badge at 0, Chats ends with
    `RowsNotShown` showing 1. Add a second undecodable row to a third
    conversation with no other row: it has no Chats row, and
    `RowsNotShown` shows 2. Add a third undecodable row as B's newest stored
    row, with the app restarted so the session holds none of B's
    rows: B's preview and time are those of its newest row that
    decodes, and `RowsNotShown` shows 3.

    13b. **A card a page sets aside as damaged** (§6.1). The store is
    §10's, without item 13's undecodable rows (so the `RowsNotShown`
    line is not shown at first), and A's rows other than the cards
    this item plants are read and kept. A focused window reads every
    unread row a page brings. If another unread row were on the same
    page as a card, the page would take that row, as well as the
    card, out of A's badge and the `EarlierUnread` line. That is why
    the planted cards are A's only unread rows: then each page takes
    out of A's badge and that line exactly the cards it holds. A's
    window budget is small enough that A's oldest rows are past the
    first page. Each planted card is a received card whose sender is a
    contact with an accepted route.
    The damage changes only that route: it gives the route an
    `identity_key` that differs from the card's, as the recorded
    app-core test
    `a_damaged_route_key_sets_its_proposal_aside_not_the_page` does
    in-process (`crates/human/app-core/tests/window.rs`).
    The store refuses every card on a damaged route, so each step's
    cards are on a route of their own unless the step says otherwise.
    The built app offers no way to make that damage in its store, so
    each card and the damage to its route are planted while the app is
    stopped: the test writes them into the app's store, using the
    store's key. No hook in the app is needed. On the desktop the
    recorded cases plant this way
    (`tests/desktop-e2e/tests/human_app/damaged.rs`, `seed_cards` and
    `plant_damage`). Only the card of step (g) arrives while the app
    runs, delivered onto a route damaged before the start. No way to
    plant on Android is recorded, so every step is blocked on the
    Pixel, not passed. For the Pixel, each step's counts are checked
    in app-core tests through the model's state (badge, line,
    `hidden_rows`). What the desktop
    cases leave unchecked is named in that file's opening comment.
    (a) Plant one such unread card as A's oldest row and start the
    app. A's badge and `EarlierUnread` count it; `RowsNotShown` does
    not show. Open A and page up to it: the page that holds it shows
    no item for it, A's badge and the line drop by 1 at that page
    (the line goes when that was its last row, focus as §7's row for
    a count reaching zero), `RowsNotShown` shows 1, and nothing is
    announced.
    (b) Close A and open it again, paging up as far as in (a): no
    count changes a second time (`RowsNotShown` still 1). Nothing in
    the window shows whether a page was fetched for the first time or
    again, so this step checks only the counts. That a page fetched
    again takes no card out of the counts a second time is checked
    in app-core
    (`a_card_set_aside_moves_once_out_of_the_count_and_into_the_hidden_rows`).
    (c) Make the app list the conversation summaries again, as the
    client's `UnreadInStore` event does. On the desktop, send SIGUSR2
    to a client built with its `test-hooks` feature
    (`apps/human-desktop/src/relist.rs`), and wait until the client
    prints the line
    `human-desktop: test-hooks: summaries listed again (UnreadInStore)`
    on standard error. Android has no way yet to make the app list
    the conversation summaries again, so on the Pixel this step is
    blocked, as every step is. A's badge and
    `RowsNotShown` do not change.
    (d) On a fresh store, plant two such cards on one route, next to
    each other among A's rows past the first page, and start the app:
    the page that holds them takes 2 out of A's badge and the line,
    and `RowsNotShown` shows 2.
    (e) Plant one as the only row of a third conversation C: at start
    C is on Chats with badge 1 and the preview `CardPreviewReceived`;
    opened, its badge reads 0, it shows no item, and it shows the
    empty-conversation offer `ShareCardOffer` (§6.1). No client builds
    that offer yet (contact-cards §5.3), so the clause on
    `ShareCardOffer` is not met on any platform until the offer is
    built; the rest of the step is checked without that clause. In
    the narrow layout, go back to Chats: C is still listed. In the
    wide layout, open another conversation: C is still listed.
    (f) On Android, remake the window (rotate, or the app locale
    changed) with A's card already taken out of the badge: A's badge
    and `RowsNotShown` stay as they were.
    (g) With Chats shown, deliver a card into B from a sender whose
    route is damaged: B's badge does not change, and no row in B shows
    the card (only the problem `UnreadNotListed` reports it). Make the app list the conversation summaries again, as
    in (c): B's badge rises by 1. Open B: its page takes the card out
    of B's badge, and `RowsNotShown` rises by 1.
    (h) End the process (quit on the desktop; on Android, kill it in
    the background) and start again: each planted card is counted in
    its badge again, and `RowsNotShown` does not count a card until
    the page that holds it is fetched (it does not show right after
    this start). With the app quit, the command-line client's
    `status` prints no `undisplayable` line (with `--json`,
    `undisplayable` is 0), since it fetches no page (§6.1).
14. **The held-row ceiling** (§5.1), with a test ceiling small enough
    to reach (the builder's hook) and the session bound out of reach.
    (a) Open A in a focused app window, at its newest row; take focus
    away from the app window and deliver more unread rows to A than
    the ceiling. Nothing is announced and no limit row shows. Give
    focus back: the rows held are read; A's badge counts the unread
    rows released; `EarlierUnread` lines, at the top and in each gap,
    show counts that together equal A's badge. The newest row, the
    rows in view and the focused item were never released. Scroll up
    to a gap: its rows load where they belong, the view does not move,
    and its line's count drops; when the count reaches zero with focus
    on the line, focus is on the row that was just below it. (b) Fill
    A with kept rows between read ones, note the order of every row,
    then page up past the ceiling and come back down, once by
    scrolling and once by moving focus only (Tab on the desktop,
    TalkBack's swipe on the phone): every gap loads as it is reached,
    and the rows are in the noted order, none missing and none twice.
    Restart the app: the store is as it was before (a) and (b), less
    the rows read. (c) In a gap, coming from above: make the gap's
    next read fail (a test hook). The failure row shows directly below
    the row above the gap and its text is announced once; focus on
    that row stays where it was. Move focus to its Try again and press
    it with the read still failing: the row stays, focus stays on Try
    again, and the failure is announced once more. Remove the failure, move focus to Try
    again and press it: the page loads below the row above the gap,
    and focus is on the item that was just below the failure row. With
    the session bound brought within reach (the hook of item 12), the
    gap's next page shows the limit row on the side that fetched,
    with nothing dropped. Press `EarlierShowAnyway` with focus on it:
    the page loads below the row above the gap, focus is on the item
    that was just below the limit row, and the bound drops rows as in
    item 12. With focus on the row above the gap, let a further page of
    the gap arrive from the upper side: focus stays on that row and the
    view does not move. (d) Set the session bound out of reach again (the hook of
    item 12). Close A and reopen it, so that paging asks again (§7.1),
    and make a gap holding more unread rows than two pages bring, as in
    (a). Make the gap's next read fail, and scroll up until the row
    below the gap comes into view. The failure row shows directly above
    the gap's line. Remove the failure, move focus to Try again and
    press it: focus is on the gap's line, and stays there once the page
    arrives, since the gap still holds unread rows. Now set the bound
    so that the session holds as many session-only rows as it allows,
    as in item 12, and move focus down from the line to the row below
    the gap and back up to the line. The limit row shows directly above
    the line, with nothing dropped. Press `EarlierShowAnyway` with
    focus on it: focus is on the line. (e) With the session bound out of reach, close A and reopen it, so
    that paging asks again (§7.1), and make a gap holding more kept
    rows than two pages bring and no unread row, as in (b), so that
    the person is above it. Make the gap's next read fail and
    scroll down until the row above the gap comes into view: the
    failure row shows directly below that row, with no line in the
    gap. Remove the failure, move focus to Try again and press it:
    focus is on the row below the gap, and stays there once the page
    arrives. Now set the bound so that the session holds as many
    session-only rows as it allows, as in item 12, and scroll down
    until the gap's upper side is reached again: the next page loads,
    with no limit row and nothing dropped. Then the top edge: with the
    bound still full and the store holding only kept rows older than
    A's top edge (a test hook that makes them so), so that no
    `EarlierUnread` line shows at the top, scroll to the top edge: the
    next page loads,
    with no limit row and nothing dropped. Control: give A one unread
    row older than the top edge (a test hook), so that the line shows,
    and reach the top edge again: the limit row shows.
15. **Photos on demand** (§11), with photo loads slowed by a test hook.
    The Contacts list, and Chats and the app bar once they draw contact
    avatars, show a contact's initials
    on its hue, at the photo's size, then the photo in its place:
    nothing else in the row moves, nothing animates and nothing is
    announced. A photo that cannot be read leaves the initials. A
    contact page opens with its photo, never the initials first; with
    the photo made unreadable (a test hook), it opens with the initials
    and Remove photo, and Remove photo removes the stored photo. A
    proposal shows its neutral avatar, as contact-cards §5.4 says. With
    a contact's avatar in view, Remove photo on its page (wide layout)
    replaces the photo with the initials at once.
16. **One contact named** (§11): with two contacts "Anna Rossi" on
    other PeerIds, a card "Anna Rossi" from a third PeerId shows
    `CardSameName` naming the one whose PeerId sorts first by code
    point (contact-cards §6.2's tie-break; the fixture's two PeerIds
    first differ at an uppercase and a lowercase letter, such as
    `…KooWB…` and `…KooWa…`, and the one with the uppercase letter is
    expected), and Open your contact opens that
    one, not the other; with three contacts
    on one PeerId, a card from a fourth route of that PeerId shows
    `CardSharesDeviceMany` naming the first of them in that order and
    2 others. Both hold with the Contacts list scrolled to its end and
    with it never opened.
17. **A reply's line** (§5.2). (a) Now: in A, a reply whose target is
    held shows `ReplyPresent`. Dismiss the target: while its snackbar
    is open the reply shows `ReplyUnavailable`; press Undo:
    `ReplyPresent`. Dismiss it again and let the snackbar close: the
    reply shows `ReplyUnavailable`. Then a release in view: give B
    kept rows only, its oldest the target, a reply to the target more
    than two full views below it, and fewer rows below the reply than
    lie between the reply and the target. Open B in a focused app
    window and scroll up until the target loads, so that B holds every
    row. Set item 14's test ceiling to the number of rows B holds.
    Scroll down until the reply is in view and neither the target nor
    the row after the target is, so that the top edge that a release
    leaves is out of view too, and move focus to the reply. Take focus
    away from the app window and
    deliver one row to B; the row stays unread and so is a stored row
    the ceiling counts (§1, §5.1): the ceiling releases the held row
    farthest from the focused reply, that is, the target, and the
    reply, still in view, shows `ReplyUnavailable` (§5.2's interim).
    Nothing is announced. Give focus back to the app window: focus is
    on the reply, which still shows `ReplyUnavailable`. Set the test ceiling out of reach and, on
    the desktop, move focus up to the top edge with the keyboard
    (Shift+Tab or the arrow keys); the view may follow focus, so the
    reply need not stay on screen. The target loads, and in the
    accessibility tree the reply row's text changes from
    `ReplyUnavailable` to `ReplyPresent`, with nothing announced for
    the change and focus where the person moved it. Scroll back down:
    the reply shows `ReplyPresent`. Under the full rule (part (b)
    below), a release changes no line at all. On a desktop with a screen reader,
    the line is read as part of its row in both states. (b) Blocked
    until the store can be asked by message id (§5.2): a reply whose
    target is released by the ceiling, or is kept and older than
    anything loaded, shows `ReplyPresent`; a reply whose target was
    dropped by the session bound (item 12) shows `ReplyUnavailable`;
    and a reply on screen whose target is released keeps
    `ReplyPresent`.

**Test of §2's hypothesis** (with people, when there is a session to
run): give a participant the flooded A and ask them to find the first
message they have not read. Success: they find it without help, by
scrolling or moving focus up, and say what the line told them.
Record hesitation, scrolling down to look, and misreadings of the
line. Two of five failing is enough to reopen §6.

## 11. Contacts and card proposals

- **Card proposals are conversation items** (`human-client-ui.md`
  §3), so they ride their conversation's window like messages, and are
  counted by `EarlierUnread`. A trusted peer can send many cards, so
  they are not always few. A proposal not yet loaded is unread and
  survives exit (c).
- **What a proposal shows that depends on other rows** — the
  same-name note, the contact it will update — comes from the store,
  never from what the window holds. (Until ADR-0067 decision 5
  withdrew the key-change proposal, a proposal could also show a key
  change.)
- **No list on a proposal to cap** (U3 of QUESTION 01a17dc9). A
  proposal names one contact: `CardSameName` and its Open your contact
  link name one, and case P's `CardSharesDeviceMany` names one and the
  number of the others (contact-cards §5.4.1). Which one, when several
  match, is the first in the Contacts list's order, read from the
  store; contact-cards §5.4.1 says so once. On a contact page,
  `ContactSharesDevice` has one line for each other contact on that
  PeerId (contact-cards §6.3): all are shown, and they are at most 63,
  since a 65th distinct source endpoint of a peer is malformed and
  stores nothing (§3, architect-cto's REPLY 01a17be2).
- **Photos may load on demand** (U2 of QUESTION 01a17dc9). Wherever
  a contact's avatar is drawn at contact-cards §6.1's sizes (the
  Contacts list, Chats, the app bar, the contact page), a contact whose
  photo has not arrived shows its initials avatar (contact-cards §6.1), at
  the photo's size, and the photo replaces it in place when it
  arrives: nothing else moves, nothing animates, nothing is announced
  (the avatar is not read, contact-cards §6.1), and the accessible
  label does not change. A photo that cannot be read leaves the
  initials. A photo shown in a row that stays in view is not released
  back to the initials; a photo the contact no longer has (Remove
  photo, an accepted card that removes it) goes at once, as today.
  Two places are not covered: a
  proposal shows no contact's photo at all (its neutral avatar,
  contact-cards §5.4), so nothing loads there; and a contact page, where the
  person acts on the photo (Remove photo, contact-cards §6.3), opens
  with its photo: opening the page waits for its one photo, with no
  loading state, so that it never shows initials for a contact whose
  photo can be read. If that wait can be long enough for a person to
  notice (more than about 100 ms on the Pixel 9a), the builder says so
  and a loading state is added here, as §3 says of opening a
  conversation. A photo that cannot be read shows the initials there
  too, and Remove photo stays, since the contact still has a stored
  photo the person can remove. A third place needs nothing: the
  confirmation row that replaces an accepted proposal (contact-cards
  §5.4.2) shows the photo decoded by that Accept; reloaded later, it
  follows the lists' rule above. Evidence: the avatar is decoration, never
  a trust signal (contact-cards §3), so a moment of initials misleads
  no one about who a contact is; on the contact page the photo is what
  the person acts on. Chats and the app bar draw the PeerId's
  letters in today's build, not yet §6.1's contact avatars (QUESTION
  01a18b25, U4); this rule acts there from when they do, and item 15's
  checks there wait for it. When that is built is outside this note.
- **The Contacts list has no visible edge.** It grows only by the
  person's own Accepts. If the builder pages it, the paging is not
  seen: no progress row, no failure row unless a read fails. Every contact's name must be known for
  conversation titles and for proposals' notes whatever is loaded.
- **When the contacts cannot be read** (U-b of QUESTION 01a17e5d).
  All contacts are read at start, page by page, with no paging the
  person sees, so a failure is the whole read failing. The Contacts
  list then shows no partial list: one failure row stands alone at
  the top, under the app bar, in place of the rows and of
  `ContactsEmpty`, which would claim there are no contacts. The row
  is `EarlierLoadFailed`'s pattern (§8): `ContactsLoadFailed`, then a
  Try again button (`TryAgain`). Pressing Try again reads every contact
  again. The failure row goes at once, and focus goes to the page's
  title as app-placed focus (the title is where Contacts puts focus on
  opening, contact-cards §9 item 1). Its place stays empty until §5's
  progress row, named `ContactsLoading` here, shows there after 250 ms, if the read has not answered
  by then. With the button gone, no second read can start while one
  is in flight. Success shows the list, with focus on its first row,
  else on `ContactsEmpty` when the store holds no contact (contact-cards
  §9 item 1's rule), if focus was still on the title. A failure shows
  the failure row again, with focus on Try again if it was still on
  the title. `ContactsLoadFailed` is announced
  once, politely, when the failure arises while Contacts is open, a
  failed Try again included. A Contacts list that opens already
  showing it announces nothing, because the row is the first item read
  there. While the contacts are unread, a conversation title on Chats
  and in the app bar has no contact name to use, so it is the title of
  a conversation under no contact: the short PeerId, with the route
  label only where `human-client-ui.md` §4 asks for it (`DirectTitle`). It takes the contact's
  name once a read succeeds, from Try again or the next start.
- **Nothing writes a contact while the contacts are unread.** A card
  proposal's case, its same-name warning (`CardSameName`) and its
  Accept label are decided by comparing the card with the contacts
  (contact-cards §5.4.1). That comparison is a security surface
  (ADR-0059: a second contact with an existing name is shown as such
  before acceptance), so it is never made against contacts that could
  not be read. While they are unread, a proposal shows its heading,
  PeerId and Decline as usual, and in place of its case line
  `CardContactsUnread`: "InterWeave could not read your contacts to
  compare this card with them, so you cannot accept it yet. To read
  your contacts again, choose App options on the Conversations screen,
  then Contacts, then Try again." It offers no Accept,
  so its right swipe does nothing (contact-cards §5.4.4, a row with no
  Accept); a left swipe still declines it, and its menu and its screen
  reader actions (contact-cards §8) offer no Accept. Its one button is
  Decline, first in contact-cards §5.4's stacked layout as always
  (Decline above Accept), with no space kept below it for Accept; it is
  never the one-button Close row of case S, which declines nothing
  (QUESTION 01a18b25, U6). When the contacts are read and Accept comes
  back, the lines above the buttons change too (the case line, and
  `CardSameName` with its link where it applies), so the row may move;
  nothing is announced (above). After an Undo of its Decline, focus
  goes to its Decline, since the row has no Accept (contact-cards §9's
  row for that Undo names Accept). Details' naming by hand (contact-cards §5.6) is withheld in
  the same way, with `NamingContactsUnread` in its place, because it writes a
  contact without knowing whether the route is already under one.
  When a read succeeds, from Contacts' Try again or the next start,
  every such proposal shows its case and its Accept. That is a change
  the person did not ask for: nothing is announced and focus does
  not move, as for a proposal's other lines. A notification's title
  falls back as the conversation's title does (contact-cards §5.7.5
  uses it). Since nothing is written meanwhile, the Contacts list
  never has to show a contact while its read has failed.

## 12. Deliberately left out

- **Read by what is on screen** instead of by what is held. Today a
  conversation reads every row it holds, on screen or not; this note
  keeps that, and a page loaded above the person's position is read
  before they scroll to it.
- **A jump to the first unread, or to the newest from far up.** Not
  designed; §10's test decides whether the first is needed.
- **A warning before opening a conversation near the session bound**
  (§7.1): opening drops read rows as it does today.
- **A loading state for opening a conversation** (§3), until a
  measurement says it is visible.
- **How the window is held and its budget figures**: the builder's.
  When paging may push read rows past the session bound is §7.1's.
- **An exact limit row at the bound** (§7.1). With the session at the
  bound and unread rows still to load on that side, the limit row
  shows before the next page is read, so it shows even when every row
  of that page is kept and showing it would drop nothing; pressing `EarlierShowAnyway` then drops nothing. Accepted:
  knowing it beforehand needs the page's rows read first, and the cost
  is one question the person did not need.
- **A line inside a conversation for a card set aside as damaged**
  (§6.1). The person who opens a conversation from a badge of 1 and
  meets no item is told only by `RowsNotShown`, at the end of Chats.
  Accepted: only store damage makes such a card, §6.1 already keeps
  every per-conversation count out, and a line here would need words
  for a cause the person cannot act on.
- **A corrected Chats preview for a card set aside as damaged**
  (§6.1). The summary the start read still says
  `CardPreviewReceived` for the session, though the conversation shows
  no card. Accepted for the same reason: correcting it means reading
  the summary again per session for a row only damage makes.
- **A badge count at the arrival of a card whose contact rows the
  store refuses as corrupt** (§6.1): from the arrival until the next
  time the app lists the conversation summaries, or until the next
  start, such a card is in no badge, and the problem
  `UnreadNotListed` is the only report of it. Accepted: telling the
  model of the arrival would add a code path for a card that only
  damage to the store makes, and §6.1 holds for the card from that
  listing onward.

## 13. Questions

- **J1, rust-ui-dev-02** (from j273), answered (REPLY 01a26de7-55c5):
  the arrival does not count such a card; the next relist of the
  conversation summaries or the next start does, and §6.1 holds from
  then. Written in §6.1 and §12.

- **Q1, architect-cto** (put to them by rust-ui-dev-02 with REPLY
  01a17bd8): pending rows have no count ceiling, so holding every one
  (§3) is safe from a peer but not bounded. A ceiling would be a
  product rule (Send refused past a count, with a reason); whether it
  belongs to this fix or a later one is theirs. If one comes, this
  note adds its refusal state.
- **Q2, rust-ui-dev**: answered by the code. The session bound drops
  the row that became session-only first (`UiModel::evict`), so it
  would drop the newest rows of a flood first; §7.1 keeps that order
  and makes paging past the bound the person's informed choice.
- **Q3, architect-cto**: answered (REPLY 01a17be2). At most 64 direct
  conversations per peer; a 65th source endpoint is malformed,
  counted, and shows nothing (§3). From the Stage 22 release the 64
  are per identity (A 2026-11-19, OBSERVATION 01a1f387; §3).
- **Q4, architect-cto**: answered (REPLY 01a17be2). (a) is every
  decodable unread row; the hidden count is the rest, reachable at
  zero (§6.1). Since architect-cto's REPLY 01a26ddf-5339, (a) is
  every decodable unread row except the cards a page has set aside
  this session; the hidden count includes those cards (§6.1).
- **U1 to U4, rust-ui-dev-02** (QUESTION 01a17dc9): answered here. U1,
  the held-row ceiling, releases rows silently and never shows the
  limit row (§5.1). U2, initials until the photo arrives, holds
  wherever contact avatars are drawn, not on the contact page (§11). U3, no list on
  a proposal to cap; which contact is named is contact-cards §5.4.1's
  rule (§11). U4, the limit row a page early, is rejected: it shows at
  the bound, and a page near it is shortened (§7.1).
- **U-a and U-b, rust-ui-dev-02** (QUESTION 01a17e5d): answered here.
  U-a, the preview holds at most 160 characters and 1 KiB, cut after
  it is computed (§3). U-b, a failed contacts read shows its row alone
  with Try again, and nothing writes a contact until a read succeeds
  (§11).
