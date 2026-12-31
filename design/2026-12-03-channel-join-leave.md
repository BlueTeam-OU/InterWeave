# Join and Leave a channel, per identity — desktop and Android

Status: proposal, 2026-12-03. Asked by architect-cto (REQUEST
01a2394a, job j238). The rule is STATE.md's paragraph "An identity's
joined channels" (A 2026-12-03, as revised in review in #820 and
amended in #821, on main at a090a6251), and the criterion is the
`human-client-ui.md` §13 bullet that came with it. This note places
the two controls and what the person is told. It does not restate
the rule: where this note and the rule differ, the rule governs, and
the difference is a defect of this note.

Revised 2026-12-07 for architect-cto's rulings of 2026-12-05 (STATE.md
A 2026-12-05, commit 1990d48fb; their REQUEST 01a24586): nothing of a
Leave is kept (§6.4, §7.3), the stored join's `joined_at` orders the
list (§5.3), a Leave cancels each pending post as a single Cancel does
(§7.2, §7.3), and a Leave is refused where its pending posts cannot be
counted, or where, at the write, either their total or the count of
those that may have reached the channel is higher than the dialog said
(§7.2, §7.3).
In the same change, the answers to rust-ui-dev-02's U1 to U9 (their
QUESTION 01a2457e) are written where each applies. Revised again the
same day for architect-cto's ruling of 2026-12-07 (their REPLY
01a24df5, (a); STATE.md A 2026-12-07, which was then on their supply
branch and lands with rust-ui-dev-02's j230 build): the two counts the
dialog shows, not a list of posts, are what the person consents to, so
if, at the write, neither count is higher than the dialog showed, the
Leave cancels the posts it finds, including a post queued while the
dialog was open (§7.2).

Owner of the design: ux-designer. The words are language-culture-en's:
§9 names each string, where it shows and what it must say, and the text
column holds proposals until their pass. Both clients render the same
Slint UI (`crates/human/ui-slint`) from the same `ui-model`. "Narrow"
and "wide" are the layouts `app.slint` already has. The screens follow
`design/2026-11-04-identities.md` (from here on "identities"), its §4
rules and its §5 table of the identity in front. The page and its
refusal lines take the shape of add-a-peer's Add an address
(`design/2026-10-22-add-a-peer.md` §5.3). Built by rust-ui-dev-02
(store, model, desktop) and rust-ui-dev-01 (Android) under plan §30
steps 2 and 3. The command-line client's commands are not designed
here (§13).

## 1. What the build holds today

Read against `origin/main` 3fd04b0ec:

- A channel appears only as a conversation row, titled `#` plus its
  ChannelId (`model.rs`, `drawn_title`). Its Details show the ChannelId
  with Copy. Its overflow holds Hide conversation and Details, and no
  Share.
- A client joins only `channels.desired`, at a session's open
  (`client.rs`, the loop over `config.channels`). The first refused
  join closes the session. The person then sees the session notice
  `Refused` ("Could not open the session: {reason}"), or Reconnecting
  when the error is one the client retries. Nothing calls `leave`.
- **Words of this note.** A *stored join* is the store's content-free
  record of one identity and one ChannelId (STATE.md's "row"). A *row*
  is a line of the Chats list. The two are never the same word here.
- No screen takes a ChannelId as input. The command-line client parses
  one (`#<channel>`) only to name a conversation.
- A ChannelId is 1 to 128 ASCII bytes. Its first byte is a letter or a
  digit, and every other byte is one of `A-Z a-z 0-9 . _ : / -`. Case
  matters (ADR-0025; `ChannelId::parse`, `ids.rs`).

So nothing a person does today joins or leaves a channel. Everything
below is new, except the Chats menu, the conversation's overflow and
Details, which gain items.

## 2. The person's goals

- **Join**: "I was told the name of a channel. I want to read it and
  post in it, as the identity I am using now." The person knows the
  name as text, often with a `#` in front, because that is how the app
  and people write it. The person does not know the byte grammar. The
  person may not know whether the channel exists: a ChannelId is only
  a name, and nothing can tell the person whether anyone posts in it.
- **Leave**: "I no longer want this channel's posts under this
  identity." The person needs to know, before leaving, what happens to
  the posts already here, and that posts sent while away are not
  received.
- **Knowing it worked**: after a Join, the channel is on the Chats list
  of the identity that joined it, and of no other. After a Leave, the
  channel's posts stop. When a join the person made earlier does not
  hold at a start, the person learns this on that channel's row, not
  from a notice about the whole app.

## 3. Rules every screen here keeps

Identities §4 stands. In addition:

- **Join and Leave act as the identity in front, and as no other**
  (STATE.md, A 2026-12-03). With two or more identities held, each
  screen here names that identity in words. With one, it names none
  (identities §4, first bullet). Nothing here chooses an identity: to
  join as another identity, the person switches first on Chats, as for
  a new conversation (contact-cards §5.7.4).
- **A ChannelId is drawn as the app draws it today**: `#` then the id,
  in the code font, never truncated. Where a line is too narrow, it
  breaks at any character, as add-a-peer draws an address. In a
  right-to-left layout the id stays a left-to-right run, isolated from
  the text around it.
- **No count, list or state on these screens is computed from another
  identity's joins** (identities §4). No screen tells the device's
  subscription limit apart from another refusal (§6.3).

Identities §5's table gains two rows:

| # | screen | acts | how it names the identity, both platforms |
|---|---|---|---|
| N15 | Join a channel | join | `JoinAs` under the title |
| N16 | a channel's Leave dialog | leave | the dialog's text names `{identity}` (`LeaveBodyAs`) |

## 4. Where Join stands

**Join a channel** (`JoinChannelTitle`) is the first item of the Chats
app bar's menu (⋮, `AppOptions`), above Trust. It is there on both
layouts and both platforms, and with one identity held or several. It
is the one item of that menu that adds a row to the list the menu sits
over, so it goes first.

**Alternative named:** a floating action button on Chats. Rejected for
now. A permanent control on the list for an act most people make
rarely would cost space on every Chats screen. It would also take the
place where plan §18 carry 11's new-conversation flow is likely to
stand, before that flow is designed. If that flow is designed with a
"new" button, Join belongs in it as a second choice, and this section
is revised then.

**Alternative named:** a Join control inside a channel's conversation.
Rejected as the only entry: before a Join, the identity has no
conversation of that channel. A conversation that the identity has
left shows **Join again** (§7.3), and a channel not joined shows
**Join** (§6.4), each the same act for that one ChannelId: Join again
while the process that ran the Leave remembers the Leave, and Join
once that process has ended or no longer remembers the Leave (§7.3).

## 5. The Join page

A full-screen page on a narrow layout and a dialog on a wide one, as
add-a-peer's Add an address is. Top to bottom:

- the top bar: back arrow (`JoinClose`), title `JoinChannelTitle`;
- `JoinAs` ("You are joining as {identity}."), only with two or more
  identities held;
- the field `ChannelIdField` ("Channel ID"): single line, code font,
  no autocorrect, no autocapitalisation (case matters), and on Android
  the keyboard for visible-password text, so that no suggestion
  rewrites the id;
- the helper `ChannelIdHelp`: what a channel ID may contain, said for a
  person, and that capital letters count;
- **Join** (`JoinAction`), filled.

Enter in the field presses Join. Back (Android), Escape (desktop) and
the back arrow close the page with nothing changed, except while a
Join runs (§5.2).

### 5.1 What the client checks before it asks

When Join is pressed, the client reads the field and checks it in this
order. The first check that fails decides what is shown, and nothing
is sent.

1. **Trim.** Spaces and tabs at both ends are dropped. Then one
   leading `#` is dropped, because the app writes every channel as
   `#` and an id, and a person copies it that way. `#` is not a legal
   byte of a ChannelId, so dropping it can never turn one channel into
   another.
2. **Empty**: `ChannelIdNeeded` under the field.
3. **Grammar** (`ChannelId::parse`): the refusal under the field,
   shown as three texts, as add-a-peer §5.3 shows a refusal: the lead
   `JoinRefusedLead` ("Not joined:"), the id as typed (after the trim)
   in the code font, then the reason. The client checks, in this
   order, and the first that fails is the reason:
   - any character that is not ASCII: `ChannelIdChar`, naming it.
     This check comes before the length, so that after it a character
     is a byte, and the count the person reads is the count of what
     they typed;
   - more than 128 characters: `ChannelIdTooLong`, with the count;
   - a first character that is not a letter or a digit:
     `ChannelIdFirst`;
   - any other character that is not allowed: `ChannelIdChar`, which
     names the first such character, quoted, with its position.
   A space inside the id is such a character. It is named in words
   (`ChannelIdSpace`), not shown as a blank between quotes.
   **A character here is what the person sees as one** (a grapheme
   cluster): "e" followed by a combining acute accent is one character,
   named whole, and every position, the first being 1, counts such
   characters (rust-ui-dev-02's U3, j254). Within the named character,
   each code point that would show as nothing or as a blank between
   the quotes is named by its code point, as `<U+200B>`. These are a
   control character, a code point that Unicode makes default-ignorable
   (the set that `visible_destination` names in the same way in a
   link's destination), and every space other than the ASCII space, a
   no-break space (`<U+00A0>`) among them. Every other code point is
   shown as itself, so "a" followed by U+200D is named `a<U+200D>`.
   After the first check every character is one ASCII byte, so the
   count that `ChannelIdTooLong` names is both the characters and the
   bytes.
4. **Already joined by this identity.** The identity in front is the
   first identity, and `channels.desired` holds the id: answered as
   joined, and nothing is written (STATE.md). Or the identity has a
   stored join for the id, and its session holds that join now:
   answered as joined in the same way, since STATE.md answers a Join
   of a channel that the identity already holds a stored join for as
   joined, and writes nothing. In both cases the page closes, the
   channel's conversation opens, and a snackbar shows. For a stored
   join it is `AlreadyJoined` (one identity held) or `AlreadyJoinedAs`
   (two or more). For a `channels.desired` channel it is
   `AlreadyJoinedSettings` (one identity held) or
   `AlreadyJoinedSettingsAs` (two or more): this device's settings join
   the channel for this identity, so the join is the settings' and the
   Join stored nothing (architect-cto's REPLY to 01a23972, point 3:
   the answer says whose the join is).
   **A stored join that the session does not hold now** (refused at
   the session's open, §8): answered as joined too, as STATE.md says:
   nothing is written and the session is not asked. The page closes
   and the channel's conversation opens, showing §8's
   `ChannelNotJoinedLine` with its Try again, which takes focus. No
   snackbar shows: "already joined" would contradict the line the
   conversation shows ("Not joined now"), and the line already says
   what is true and offers the act that joins.
5. **This identity has 64 stored joins**: §6.2. In practice the page shows
   this before the person types (§6.2), so this check catches only a
   race with another window or the command-line client.
6. **The identity in front holds no session**: §6.1.

Only an id that passes 1 to 6 is sent to the session.

### 5.2 While the Join runs

From the press until the session answers, and the store commits the
stored join on that answer:

- Join shows a progress indicator inside itself and is inert. A second
  press does nothing. Its accessible name is `Joining`
  ("Joining {channel}").
- The field is read-only and keeps its text.
- Back, Escape, the back arrow and a tap outside the dialog do nothing,
  as in identities §7, "While Remove runs". A Join cannot be stopped
  halfway. The session may already hold the join when the answer is
  lost. A page that closed would then leave the person with no answer
  for a channel that might be joined.
- The wait is bounded by the session call's own time-out (the
  transport's). This design adds none. When the wait ends with no
  answer, the outcome is §6.4's.

### 5.3 When the Join is done

The page closes, and the channel's conversation opens: in the pane on a
wide layout, full screen on a narrow one. The snackbar `ConfirmJoined`
("Joined {channel}"), with no action, shows in the conversation and is
announced politely. The conversation is empty until the first post
arrives. Its empty state reads `ChannelNoPostsYet`. On Chats, the
channel's row is on the list from this moment, with no message. Its
second line reads `ChannelNoPostsYet`, and the row is ordered by the
time of the Join until a post arrives.

**Where a channel's row stands in the list** (rust-ui-dev-02's U2;
STATE.md, A 2026-12-05: the stored join carries `joined_at`, the time
of the person's own Join). Chats orders its rows by a time, the most
recent first. A channel's time is the later of two times: the time of
the newest of its posts that the client holds, and its stored join's
`joined_at`. So a channel just joined stands at the top, and stays
there after a restart, until other rows have something newer. A
channel joined again with older unread posts still held stands at the
time of the new Join, not at the time of its old posts: the Join is
what the person just did. A channel of the
first identity's `channels.desired` that a stored join also names has
that join's `joined_at` as its join time, as any joined channel does.
A channel of the configuration with no stored join
has no join time. Before its first post it stands after every row that
has a time, and such channels are ordered by ChannelId, byte by byte,
so that each start lists them in the same order. The client's start
gives them no time: a time taken at each start would move them to the
top at every start, for no act of the person's. From its first post,
such a channel has the time of the newest of its posts that the client
holds, as any channel does, and stands among the timed rows: a post
that has just arrived puts it at the top. A post that is read and not
kept still gives the channel its time while the client holds the
post: until the client is restarted,
or until the session's bound drops the post (start-window §7.1). Once
the client holds no post of the channel, no post gives the channel a
time. A joined channel then stands at its `joined_at` again, and a
configured channel with no stored join again stands after every row
that has a time, ordered by ChannelId. STATE.md leaves it to this
design where a configured channel with no stored join stands before
its first post, and this design gives such a channel the place it has
before its first post, once the client holds none of its posts. The client has no record of the time
of a post it no longer holds (RETENTION.md: a post read and not kept
leaves the store), so a restart cannot give a channel back the place
that such a post gave it. To give a channel the time of such a post
after a restart, the client would need a stored time that STATE.md
does not have. Whether to add one is
architect-cto's decision, not this design's. A refused
stored join (§8) still has its `joined_at`, and its channel is ordered
by that time, as any joined channel is.

**A channel with no posts is still a row.** This holds for every
channel the identity in front has joined, `channels.desired` included
(STATE.md: a joined channel is listed from its stored join, a
configured one from the configuration, before any post). Today a
channel shows only once something of it is held. The person needs to
see that the Join took effect, and an empty channel would otherwise
look like a Join that did nothing.

**A joined or configured channel's row offers no Hide conversation**, in
its overflow or by the swipe on the row (rust-ui-dev-02's U5), whether
or not a post has arrived. This applies while the identity in front has
joined the channel. It also applies while the first identity is in front
and the configuration names the channel (`channels.desired`, §7.1, which
holds the first identity's joins). In this section, "configured channel"
means a channel that the configuration names, and it has that meaning
only while the first identity is in front. On every other row, Hide is
offered only when every item the conversation shows is read and not
kept. Read alone, that rule would offer Hide on a channel with no posts,
since its conversation shows no item, and on a channel whose posts have
all been read. A joined channel is listed from its stored join, and a
configured one from the configuration, so a Hide on such a row would say
the row is hidden while the row stays on the list. The row is also the
only place where the person finds the channel again, to read it or to
Leave it: if the row were hidden, the channel would not be on the list
until a post arrives, and a post may never arrive. The way to take a
joined channel off the list is Leave (§7). A configured channel cannot
be left in the client (§7.1; `ChannelFromSettings`, §9), and its row
stays while the configuration names it. For a channel that has been left
(§7.3), or that was never joined, Hide works as on any other row.

## 6. When a Join is refused

Each refusal is shown on the Join page, under the field, with the
`JoinRefusedLead`, id, reason shape of §5.1, step 3. The field keeps
its text, and focus goes to the field with the caret at the end (§10,
F2). No stored join is written in any case of this section.

### 6.1 No session

While the identity in front is in one of identities §5.2's states in
which Send is disabled (Starting, Could not start, Off, no lease, no
room at the daemon, the device cannot store new messages), the page
shows that state's line in place of `JoinAs`, the same line the
composer shows, and Join is disabled. The field stays editable. When
the state ends, `JoinAs` comes back and Join is enabled. Nothing is
announced, and focus does not move. With one identity held, the line
is the state's form without a name, as the composer's is.

If the session is lost between the press and the call, the client
refuses before asking (STATE.md), and the reason is `JoinNoSession`
(one identity held) or `JoinNoSessionAs` (two or more):
the identity is not connected now, and the person can try again when it
is.

**Alternative named:** hide Join a channel from the menu while no
session is held. Rejected: a menu item that comes and goes teaches
nothing, while a page that says why Join waits does.

### 6.2 The identity's 64 joins

When the identity in front already has 64 stored joins, the page opens with
`JoinLimit` in place of Join. The line says that this identity has
joined as many channels as one identity can, and that leaving one lets
it join another. The field and the helper still show, so that the page
looks the same and the person can see what the act would be. This is
the pattern of `IdentityLimit` on the add form (identities §6.2).
`channels.desired` joins are not stored joins and do not count (STATE.md), so
the first identity can show more than 64 channels and still meet this
line. The line therefore says "as many channels as one identity can
join" and gives no number. A 65th Join that a race lets through to
§5.1, step 5 is refused with the same text, under the field.

### 6.3 The session refuses

The session answers the join with a refusal: `JoinRefusedSession`.
This device could not join the channel, and nothing was saved.

The client cannot tell why. The device's subscription limit (the
profile's `transport.limits.max_subscriptions`, the runtime's
`TooManySubscriptions`), the runtime's limit of 64 local joins of one
channel and a subscribe that fails all reach the client as the same
`TransportError::Overloaded` (rust-ui-dev-02's REPLY 01a23961, §14
Q1). So every refusal shows the one text, which is true of each.
`Overloaded` reads elsewhere in the client as "busy, try again", and
the client may retry a send on it. **A refused Join is never retried
by the client on its own**: it is shown, and the person decides.

No Try again is offered. The field keeps its text, and pressing Join
again is the retry. The text names no cause and promises nothing
about a later try: it never reads as "busy, try again", since a full
subscription table does not clear by waiting (architect-cto's INFO
01a23966). The one bound that STATE.md gives a text of its own is the
identity's 64 stored joins (§6.2), not the device's limit (§14, Q1).

### 6.4 No answer, or a stored join that could not be written

- **The session's answer never came** (the call's time-out, the session
  lost during the call): the person is told `JoinFailed`: not joined,
  no join was saved, and Join can be chosen again. No stored join was
  written, so no session that opens later joins the channel. When the
  session is still open, the client then ends the session's join, so
  that the session holds no join that the person was told did not
  happen (architect-cto's ruling on §14 Q2, written into STATE.md in
  #821: the same as when the commit fails). Unlike
  `JoinRefusedSession` (§6.3), whose text promises nothing about a
  later try, `JoinFailed` says that Join can be chosen again
  (architect-cto's INFO 01a239b9, point 2: this text is the design's).
  Join stays enabled after either.
- **The session joined, and the store could not commit the stored
  join**: the client ends the session's join, so that nothing holds a
  join that no stored join stands for, and the Join is refused
  (STATE.md). The person is told `JoinFailed`, as above. If the
  store cannot commit because the device cannot store new messages,
  identities §5.2's `StorageDegraded` notice is the one that speaks,
  and the page shows §6.1's line.

**Posts a failed Join took.** In both cases above, a post of the
channel that reached the identity while the Join was in flight was
committed (a Join in flight counts as the channel's stored join),
and the post stays as unread content does; no stored
join is written. STATE.md rules this where the commit fails and,
since #821, where the answer is lost (architect-cto's INFO 01a239b9,
point 2). Such a
channel is a **channel not joined**, defined below.

**A channel not joined** (STATE.md, A 2026-12-05: nothing of a Leave is
kept). A channel is not joined for an identity when its conversation
holds an unread or kept post, when neither a stored join of the
identity nor the configuration stands for the channel, and when this
process of the app does not remember running the channel's Leave
(§7.3: the process remembers a bounded number of Leaves).
A channel becomes not joined in three ways, and the screen does not
tell them apart, because the store cannot: a failed Join's posts
(above), a channel the identity left before the app's process last
ended, and a channel left in this process that the process no longer
remembers (§7.3).
On Android the process is the app's, not its service's: a recreated
window over a running process still shows a channel left in that
process as left
(§7.3). Such a channel is listed while it holds an unread or kept post,
and no longer. It is drawn as a left channel is, with two
differences, since the screen cannot say that the identity left it:
its Chats row's second line ends with
`ChannelNotHeldTag` in place of `ChannelLeftTag`, and its
conversation shows `ChannelNotHeldLine` in place of
`ChannelLeftLine`, with **Join** (`JoinAction`) at its end, which runs
§5.1 from step 4 for this ChannelId as Join again does. Neither
text may say that the identity ever joined or left the channel, or
that it never did: either can be true (rust-ui-dev-02's U1). The
refusals of this Join show in place of `ChannelNotHeldLine` as in §7.3:
"Not joined:", then the reason. In this line, `JoinFailed` is shown
unchanged, since its text names Join, the button this line shows.
When such a channel no longer holds an unread or kept post, it is
no longer listed, as a left channel is.

## 7. Leave

### 7.1 Where Leave stands

**Leave channel** (`LeaveChannel`) is the last item of a channel
conversation's overflow (⋮, "More options"), after Details. It is not
offered (the item is absent, not disabled) when:

- the channel is a `channels.desired` join of the first identity. Those
  joins are the configuration's (STATE.md). The channel's Details then
  carry `ChannelFromSettings` (one identity held) or
  `ChannelFromSettingsAs` (two or more): this device's settings join
  this channel for this identity, and it cannot be left here. This
  holds even when a stored join of the first identity also names the
  channel (STATE.md: the configuration decides; from the client's next
  start at which the configuration no longer names the channel, the
  stored join holds the join, and Leave is offered). "The client's next
  start" is architect-cto's ruling (REPLY to 01a23972, point 2),
  written into STATE.md in #821; as first written, STATE.md said "the
  session's next open". The client's start
  is the start of its process on the desktop and the command line,
  and the start of its service on Android: each time the service
  stops and starts again, the configuration is read again
  (architect-cto's INFO 01a239b9, point 3).
- the identity holds no stored join of the channel: a channel it left
  in this process (§7.3), or a channel not joined (§6.4). STATE.md offers
  Leave only for a channel a stored join stands for.
- a Leave of the channel is running, from the dialog or from a
  snackbar's Try again (§7.3): one Leave of a channel at a time, since
  a Leave cannot be stopped halfway.

A direct conversation's overflow never shows Leave.

### 7.2 The Leave dialog

Leave opens a dialog. It does not leave at once with an undo:

- **Title**: `LeaveTitle` ("Leave {channel}?").
- **Body**, in this order:
  - `LeaveBody` or, with two or more identities held, `LeaveBodyAs`:
    {identity} stops receiving this channel's posts. Posts sent while
    it is away are never received, even if it joins again.
  - `LeaveKeepsUnread` and `LeaveKeepsKept`, two sentences, each shown
    only when its count is not zero (from the store, counted at the
    moment the dialog opens): the `{n}` unread posts stay in this
    conversation until they are read, and the `{n}` kept posts
    until they are no longer kept.
  - `LeaveReadGo` or `LeaveReadGoLater`, one of the two and never
    both, when the conversation shows posts that are read and not kept
    (§7.3):
    - holding no unread and no kept post, `LeaveReadGo`: those posts
      are no longer shown once the person closes the conversation.
      The session's bound can drop them sooner (identities §5.4,
      start-window §7.1);
    - holding an unread or kept post, `LeaveReadGoLater`: those posts
      are no longer shown once nothing unread or kept is left here and
      the person closes the conversation, or once the app's process
      ends. They can go sooner when the person reads or sends many
      more posts and messages in the meantime, in this conversation or
      in any other of the identity's (the session's bound, identities
      §5.4).
  - `LeavePending` and `LeavePendingMayHaveReached`, the identity's
    posts waiting to be sent to this channel (from the store, counted
    at the moment the dialog opens), each line shown only when its
    count is not zero. Leave cancels every one of them, as a single
    Cancel cancels it (STATE.md, A 2026-12-05, on RETENTION.md's edge
    for a cancel by the person), and these lines are what make the
    Leave a cancel by the person. With no pending post, neither line
    shows.
    - `LeavePending` counts the posts with no attempt behind them:
      `{n}` posts that have not been sent will never be sent.
    - `LeavePendingMayHaveReached` counts the posts that hold an
      attempt, whatever their last attempt said: they may already have
      arrived, and Leave cancels them without taking them back. It
      never says that they were not sent or will never be sent, which
      may be false of them (STATE.md). Remove's
      `IdentityRemoveMayHaveReached` is the precedent (identities §7).
      A post whose only attempt is known not to have left is also
      counted under `LeavePendingMayHaveReached`, not under
      `LeavePending` (STATE.md, A 2026-12-07 (ii)), for three reasons:
      the store can read only whether a post holds an attempt; such a
      post can be tried again while the dialog is open, and then the
      post may have arrived; and after a restart, the
      client already reads such a post as one that may have arrived.
      **The cost is named:** as long as the process that made the
      attempt is running, the dialog says "may already have arrived"
      of a post which that same process knows did not leave, and at
      the same time the post's row shows `Sending` (the client will
      try the post again) or `NeedsAttention` (the client will not),
      never a status that says the post may have been received. The
      dialog is cautious, never false: it says what may be. This rule
      does not change the words of a single Cancel or the status of
      the post's row.
    The two counts never overlap. The Leave carries both, and the store
    counts both again at the write (§7.2, "While Leave runs";
    acceptance 9d, third run).
  - **Where the pending posts cannot be counted** when the dialog is
    about to open, the dialog does not open, and the Leave is refused
    with nothing changed (STATE.md, A 2026-12-05): §7.3, "Leave
    failed".
  - `LeaveOthers`, shown only with two or more identities held: the
    person's other identities are not changed. It names none of them,
    and it says nothing of whether they joined (§3).
- **Cancel** first, with first focus. **Leave** filled, in the `error`
  role.

**While Leave runs**, as in identities §7, "While Remove runs": the
dialog stays open, showing what it showed. Leave shows a progress
indicator in itself and is inert, and a second press does nothing.
Cancel is shown disabled, and Escape, Back and a tap outside the dialog
do nothing, until Leave ends. Focus stays on Leave, whose accessible
name is then `Leaving` ("Leaving {channel}"). A Leave cannot be stopped
halfway: once the stored join is deleted, the channel is left
(§7.3). **Leave ends when the delete commits** (or fails). The
session's leave follows it and never holds the dialog (§7.3). The
delete is bounded as Remove's local steps are (identities §7, "While
Remove runs"): it begins within 5 seconds of the press or not at all.
When it waits longer than that on the facade's queue (a command ahead
of it), it deletes nothing, and Leave ends with `LeaveFailed`, whose
"Nothing was changed" is then true. Once the delete has begun, it
waits only for the store's write lock. In the delete's transaction
the store counts the pending posts again and compares two counts with
what the dialog said: the total of its two lines, and
`LeavePendingMayHaveReached`'s count. Where either is higher, whether
the other changed or not, the Leave is refused and nothing changes.
Without this refusal, a post that got its first attempt while the
dialog was open would have been counted under "will never be sent"
(STATE.md, A 2026-12-05; architect-cto's REPLY 01a24de3, A). Where
neither is higher, the Leave goes ahead and cancels the posts it
finds, even where it finds fewer (a post was sent or cancelled while
the dialog was open). A lower count refuses nothing by itself: where
the other count is higher, the Leave is still refused (§7.3, "Leave
failed"). The two counts are what the person consented to, not a list
of posts (architect-cto's REPLY 01a24df5, (a)). So where, while the
dialog is open, a counted post with an attempt is sent and a new post
is queued, neither count is higher, and the Leave cancels the new post
too. The person is not told that the new post, too, will never be
sent: this is a named limit of the counts. Nothing that was said of
any post is false. And if the Leave did not cancel the new post, it
would stay pending, but it could not be sent and would not be listed
anywhere (STATE.md, A 2026-12-07).

**Alternative named:** leave at once, with an Undo snackbar that joins
again. Rejected. The undo would not restore what Leave ended: posts
that arrive between the two acts are never received, and the second
join can be refused (§6.3) after the leave freed nothing for it. An
Undo that might fail and that cannot bring back what was missed is
not a way back. So the consequence is stated before the act instead
(the request's item 4). The same holds for the pending posts Leave
cancels: the dialog counts them before the act, and no Undo brings
them back. Whether STATE.md offers one was asked of architect-cto
(their INFO 01a23963, point 1), who ruled that there is none (their
REPLY to 01a23972, point 1), and STATE.md took the ruling in #821:
the dialog counted them before the act.

### 7.3 What Leave does, and what the conversation shows after

Leave deletes the stored join and, in the same transaction, the
identity's pending posts to the channel: those the store finds at the
write (§7.2). Then it ends the session's join (STATE.md). With no
session held, deleting is the whole act, and Leave works. The Done
case below is shown when the delete commits. The session's leave is
then sent without the person waiting for it, and its outcome is the
last bullet's.

- **Done**: the dialog closes, and the snackbar `ConfirmLeft`
  ("Left {channel}"), with no action, shows and is announced politely.
  The conversation stays open as it was. In place of the composer, the
  line `ChannelLeftLine` (`ChannelLeftLineAs` with two or more
  identities held) says that the identity has left the channel, with
  **Join again** (`JoinAgain`) at its end. Join again runs §5.1 from
  step 4 for this ChannelId, with §5.2's feedback in the button and the
  refusals of §6 shown in that line in place of `ChannelLeftLine`,
  each as two texts: `JoinRefusedLead` ("Not joined:"), then its
  reason. Unlike on the Join page, no id is shown between the two
  texts, since the open conversation already names the channel. In
  that line, `JoinFailed` is replaced by
  `JoinAgainFailed`, which names Join again, the button the line
  shows.
  **The posts the Leave cancelled** are treated as the posts of a
  single Cancel are (STATE.md, A 2026-12-05). Each is gone from the
  conversation at once, as a cancelled post is gone at once when its
  Cancel succeeds (the swipe note §5: "the space closes when the
  Cancel succeeds"), whether or not it may have
  reached the channel. A Cancel says "may have reached" in its
  snackbar, not on the post (the swipe note §8). The Leave says so in
  its dialog, before the act (`LeavePendingMayHaveReached`,
  §7.2), and `ConfirmLeft` does not say it again: the person confirmed
  the act with that count in front of them. A cancelled post does not
  make a conversation stay on the list. `ConfirmLeft` has no action, so
  nothing brings a cancelled post back (§7.2, the alternative named).
  **"Left" is shown only in the process that ran the Leave** (STATE.md, A
  2026-12-05: nothing of a Leave is kept). While that process runs,
  the conversation shows `ChannelLeftLine` and its row
  `ChannelLeftTag`. Once the process has ended, a left channel still
  listed is a channel not joined, and is drawn as §6.4 draws one. The
  process may also forget the oldest of the channels left in it, once
  it has left more of them than it remembers (the build's bound, 256);
  such a channel is drawn in the same way. `ChannelNotHeldTag` and
  `ChannelNotHeldLine` are both true of it: it is not joined now.
  "Left" is told only while no stored join and no configuration stands
  for the channel's join (architect-cto's REPLY 01a24de3, B). A Join of
  it again makes it a joined channel, drawn as one, and the process no
  longer tells it as left. For the first identity, a reading of the
  configuration at the client's start (§7.1: on Android, the service's
  start) that now names it does the same. A later Leave of it is told
  as left again, as any Leave is.
- **On Chats**, the conversation stays listed while it holds an unread
  or kept post, and no longer (STATE.md). Its second line ends with
  `ChannelLeftTag` ("Channel left") in words, never by an icon alone.
  The tag is a text of its own at the end side of the line, 8 dp after
  the preview, in the preview's colour and size, and in bold
  (rust-ui-dev-02's U4). No separator character stands between them:
  the gap and the weight separate them, and a separator would be one
  more character for a translation to place. In a right-to-left layout
  the end side is the left, so the tag stands at the left of the
  preview. The tag is never cut: where the line is too narrow, the
  preview is cut, and only the preview. So its words must be short in
  every language, and §9 says so with the key. A screen reader reads
  the row's preview and then the tag, as one row. `ChannelNotHeldTag`
  (§6.4) stands in the same place, in the same way.
  Hide conversation works on it as on any row. **The open conversation
  is the one exception**: it stays open as it was, read posts included,
  until the person closes it, so that nothing disappears while the
  person is looking at it. The session's bound can still drop read
  posts from the open conversation sooner, as in any open conversation
  (start-window §7.1); leaving the channel changes neither the bound
  nor the order in which the bound drops posts.
  After the person closes it, a left channel with nothing unread and
  nothing kept is not on the list, and its read posts are not shown
  again. The dialog said so before the act (`LeaveReadGo`). A left
  channel that stays listed, holding an unread or kept post, shows its
  read posts too while the process runs, as identities §5.4 says. When
  its last unread post is read and nothing is kept, it is no longer
  listed after the person closes it, and its read posts go with it, as
  `LeaveReadGoLater` said before the act. The end of the app's process
  ends them sooner, as it ends every read, not kept post (RETENTION.md),
  and `LeaveReadGoLater` says that too. This is
  narrower than identities §5.4's rule that what the session showed
  stays findable: STATE.md decides what a left channel lists, and the
  person was told first.
- **Leave failed.** Three refusals end a Leave with nothing changed,
  each with a snackbar that has **Try again**, and focus on the
  conversation's overflow button (F13):
  - the store could not delete the stored join, or the delete waited
    past its bound (§7.2): the dialog closes, and `LeaveFailed` says
    that the channel was not left and nothing changed. Try again runs
    Leave again with no second dialog, carrying both counts the person
    was told, which the store checks again at the write as for a Leave
    from the dialog (§7.2). The snackbar closes as Try again is
    pressed, and focus goes to the conversation's header title, where
    it stays while this Leave runs; `Leaving` is announced once. The
    title is not a control, and the overflow offers no Leave channel
    while this Leave runs (§7.1), so no second Leave can start before
    this one ends. The Leave then ends as one from the dialog does,
    Done (F7) or a refusal here (F13);
  - the pending posts could not be counted when the dialog was about
    to open (§7.2): no dialog opens, and `LeaveFailed` shows, as above.
    Its "Nothing was changed" is true, and the person needs nothing
    more to act on: no count was read, so none can be shown. Try again
    counts again, and opens the dialog if the counts can be read;
  - the store found, at the write, more pending posts than the dialog
    said, or more of them with an attempt behind them (§7.2): the
    dialog closes, and `LeaveFailedMorePending` says that the channel
    was not left, because the posts waiting to be sent are no longer
    what the dialog showed, and that nothing was changed. It names
    neither case, since one text must be true of both: more posts, or
    the same posts with one now sent at least once. Try again counts
    again and opens the dialog with the new counts, Cancel focused
    (F6). The person must read the new counts before anything is
    cancelled (STATE.md); the snackbar says why the dialog comes back,
    so that the person does not think that the first press did nothing
    (rust-ui-dev-02's OBSERVATION 01a24770 found that the build shows
    `LeaveFailed` here; this text is the one change asked of the
    build).
  The snackbar closes as an Undo snackbar does (the swipe note §5 and
  §6; rust-ui-dev-02's U6): at its timeout (6 s, or the platform's
  accessibility timeout where longer, waiting while the person is on
  their way to Try again, never more than 2 minutes: the swipe note
  §6), on a swipe away, when another snackbar replaces it (two
  outcomes do not replace it, because each is only announced: the
  refusal of a Cancel because too many Cancels are waiting, as the
  swipe note §8 says; and the success of a Cancel issued before the
  Leave failed, as the swipe note §6 says), when
  the conversation is no longer shown (it is closed, or another page
  opens over it: the swipe note's "leaving the conversation"), and when
  the app goes to the background or is killed. Once it closes, Try again
  is gone, and nothing was changed, so nothing is lost: Leave channel
  in the overflow is the way to try again. Where Try again had focus
  when the snackbar closed, focus goes to the conversation's overflow
  button (F15), except where the snackbar closed because the
  conversation was closed (by Back or Escape in the narrow layout):
  focus then goes to the conversation's row on the Chats list, else
  the "Conversations" heading, as the "Back to Chats" bullet of look
  spec §5 says of leaving the conversation (F16). A press that
  opens another page over the conversation, or in its place (for
  example, one of the conversation's own controls, or, in the wide
  layout, the Chats menu or another row on the Chats list), takes
  focus off Try again before the snackbar closes, so neither F15 nor
  F16 applies to that press: focus goes where that page's own
  rule sends it. Opening a notification while the snackbar shows is
  not such a press, and if opening the notification no longer shows
  the conversation, focus goes where F17 says.
  If the stored join was
  deleted and the session's leave then fails, the person is told that
  the channel was left, which is true: the client commits a post of a
  channel only for an identity with a stored join of it (or a Join in
  flight), or, for the first identity, a `channels.desired` join of it,
  and drops any other uncommitted (STATE.md). The session's join then
  ends with the session. Acceptance 9 checks that no later post is
  stored for the identity.

## 8. A stored join refused as a session opens

When an identity's session opens, it joins that identity's stored
joins. A stored join whose join is refused stays, and the refusal is
shown (STATE.md). The session stays open for everything else, which
this note reads in STATE.md's "stays a row, the refusal shown": a
session that closed would show no refusal of its own. One refused
channel never closes the session, unlike `channels.desired` today,
which is unchanged here (§13).

The refusal is shown where it matters, on that channel, under the
identity whose stored join it is:

- **On Chats**, the channel's row reads `ChannelNotJoinedNow` as its
  second line, in place of the preview, in words. The row is still
  ordered by its time (§5.3).
- **In the conversation**, `ChannelNotJoinedLine` stands in place of
  the composer, with **Try again** (`TryAgain`) at its end. The line
  gives its own reason, `ChannelNotJoinedReason`
  (`ChannelNotJoinedReasonAs` with two or more identities held): this
  device could not join the channel when the identity connected, and
  the stored join stays, to be tried again at the next connection or
  by Try again. It
  never says "Nothing was saved", which is §6.3's text for a Join from
  the page and would be false here: the stored join stays (STATE.md). Try again asks the session to join
  this one channel again, with §5.2's feedback in the button. Done: the
  composer comes back, and `ConfirmJoined` shows. Refused again: the
  line stays, and its reason is read again by the screen reader.
- **Nothing is announced at the start**, and no notice names the
  refusal across the app. The person meets the refusal on the channel,
  which is where it changes what the person can do.
- **Leave stays offered** on such a channel, with the same dialog (§7.2).
  Leaving is how the person makes room for another join.
- A later open of the session tries every stored join again. A
  channel refused at one open and joined at the next shows nothing of
  the earlier refusal.
- The identity not in front shows nothing until it is in front
  (identities §4).

## 9. Strings

Keys are suggestions; rust-ui-dev names them. The text column is a
proposal; language-culture-en writes it. `{channel}` is the ChannelId
as Chats draws it, `#` included, in an isolated left-to-right run.
`{identity}` is identities §13's. `{n}` is a count: the build chose
it for these keys (rust-ui-dev-02's U8), as `AddedLineOther` has it,
while identities §13 and most counted texts of the tree name the same
thing `{count}`. This note wrote `{count}` before. `{char}` is the
refused character, named as §5.1, step 3 names it, and `{position}` is
its place in the id, the first character being 1. An `As` key is the
form shown with two or more identities held. Where a text has "one:"
and "other:" forms, the first is for a count of 1 and the second for
any other count.

| key | proposed text | where | must say |
|---|---|---|---|
| `JoinChannelTitle` | Join a channel | Chats menu item; the page's title | the act, as a verb |
| `JoinAs` | You are joining as {identity}. | under the title (N15) | which identity joins |
| `ChannelIdField` | Channel ID | the field's label | the thing to type |
| `ChannelIdHelp` | Use only the letters a to z and A to Z, the digits 0 to 9, and the symbols . _ : / - in a channel ID. Start it with a letter or a digit. Capital and small letters are different. | under the field | what a channel ID may hold; that case matters; not the byte limit |
| `JoinAction` | Join | the page's primary; the button at the end of `ChannelNotHeldLine` (§6.4) | the act |
| `JoinClose` | Close | back arrow's accessible name | closes without joining |
| `Joining` | Joining {channel} | Join's accessible name while it runs | that it is under way |
| `ChannelIdNeeded` | Type a channel ID. | under the field | the field is empty |
| `JoinRefusedLead` | Not joined: | first of the three refusal texts on the Join page (§6), first of the two in a left channel's line (§7.3) and in a not-joined channel's line (§6.4) | nothing was joined |
| `ChannelIdTooLong` | A channel ID has at most 128 characters. This one has {n}. | refusal reason | the limit and the count |
| `ChannelIdFirst` | A channel ID starts with a letter or a digit. | refusal reason | what the first character must be |
| `ChannelIdChar` | "{char}" at position {position} is not allowed in a channel ID. | refusal reason, for any character but a space | which character, and where |
| `ChannelIdSpace` | A space at position {position} is not allowed in a channel ID. | refusal reason, for a space (§5.1, step 3) | that it is a space, in words, and where |
| `AlreadyJoined` / `AlreadyJoinedAs` | You have already joined {channel}. / {identity} has already joined {channel}. | snackbar | nothing new was done; it is joined |
| `AlreadyJoinedSettings` / `AlreadyJoinedSettingsAs` | {channel} is already joined automatically, by this device's settings. / {channel} is already joined for {identity} automatically, by this device's settings. | snackbar, a `channels.desired` channel (§5.1, step 4) | the join is the settings', not the person's; nothing was stored |
| `JoinNoSession` / `JoinNoSessionAs` | You are not connected now. Try again when you are connected. / {identity} is not connected now. Try again when {identity} is connected. | refusal reason (§6.1) | not connected now; nothing was joined |
| `JoinLimit` / `JoinLimitAs` | You have joined as many channels as you can. Leave one to join another. / {identity} has joined as many channels as one identity can join. Leave one to join another. | in place of Join (§6.2) | the limit is this identity's; leaving one frees room; no number |
| `JoinRefusedSession` | This device could not join the channel. Nothing was saved. | refusal reason (§6.3) | refused; nothing saved |
| `JoinFailed` | *proposed:* The join was not saved. Choose Join to try again. | under the field (§6.4); in a not-joined channel's line, in place of `ChannelNotHeldLine`, after "Not joined:" (§6.4) | no join saved; Join again is safe; "not joined" is said by `JoinRefusedLead` before it (§6); must not deny the posts §6.4 keeps, which a conversation of the channel may show beside it |
| `JoinAgainFailed` | *proposed:* The join was not saved, so it is safe to choose Join again. | in a left channel's line, in place of `ChannelLeftLine` (§7.3) | as `JoinFailed`, naming Join again, the only button there; must not deny the posts §6.4 keeps |
| `ConfirmJoined` | Joined {channel} | snackbar | it worked |
| `ChannelNoPostsYet` | No posts yet | an empty channel's row and conversation | joined, nothing yet; not an error |
| `LeaveChannel` | Leave channel | overflow item | the act |
| `LeaveTitle` | Leave {channel}? | dialog title | which channel |
| `LeaveBody` / `LeaveBodyAs` | You will stop receiving this channel's posts. If you join again later, the posts sent in the meantime will never arrive. / {identity} will stop receiving this channel's posts. If {identity} joins again later, the posts sent in the meantime will never arrive. | dialog body | posts stop; missed posts never come, even after a rejoin |
| `LeaveKeepsUnread` | one: 1 unread post stays in this conversation until you read it. other: {n} unread posts stay in this conversation until you read them. | dialog body, only when the unread count is not zero (§7.2) | unread posts stay, and until when |
| `LeaveKeepsKept` | one: 1 kept post stays in this conversation until you stop keeping it. other: {n} kept posts stay in this conversation until you stop keeping them. | dialog body, only when the kept count is not zero (§7.2) | kept posts stay, and until when |
| `LeavePending` | one: 1 post to this channel has not been sent. Leaving cancels it, so it will never be sent. other: {n} posts to this channel have not been sent. Leaving cancels them, so they will never be sent. | dialog body, only when its count is not zero (§7.2) | how many waiting posts, with no attempt behind them, the Leave cancels; that they will never be sent |
| `LeavePendingMayHaveReached` | one: 1 post to this channel may already have arrived. Leaving cancels it but does not take it back. other: {n} posts to this channel may already have arrived. Leaving cancels them but does not take them back. | dialog body, after `LeavePending`, only when its count is not zero (§7.2) | how many of the posts the Leave cancels hold an attempt, whatever their last attempt said (§7.2); that they may have arrived, and that leaving does not take them back; never that they were not sent or will never be sent (STATE.md, A 2026-12-05); `IdentityRemoveMayHaveReached` is the precedent |
| `LeaveReadGo` | Posts you have read and not kept will no longer be shown once you close this conversation. | dialog body, only when such posts are shown and nothing unread or kept is held (§7.2) | read, not kept posts go from view after closing; no promise that they stay until then, since the session's bound can end them sooner (identities §5.4) |
| `LeaveReadGoLater` | Posts you have read and not kept will no longer be shown once nothing unread or kept is left here and you close this conversation, or once InterWeave stops running. They can go sooner if you read or send many more posts and messages. | dialog body, when such posts are shown and an unread or kept post is held (§7.2) | read, not kept posts go when the conversation empties and is closed, or when the app's process ends, and can go sooner; no promise that they stay until then |
| `LeaveOthers` | Your other identities are not changed. | dialog body, two or more identities | the others are not changed; names none |
| `LeaveAction` | Leave | dialog primary | the act |
| `Leaving` | Leaving {channel} | Leave's accessible name while it runs (§7.2); announced once while a Leave from a snackbar's Try again runs (§7.3, F10) | that it is under way |
| `ConfirmLeft` | Left {channel} | snackbar | it worked |
| `ChannelLeftLine` / `ChannelLeftLineAs` | You have left this channel. / {identity} has left this channel. | in place of the composer | left; no posting |
| `JoinAgain` | Join again | at the end of `ChannelLeftLine` | joins this channel again |
| `ChannelLeftTag` | Channel left | a left channel's Chats row | left, in words; never "Left" alone, which reads as a direction; short in every language, since it is never cut (§7.3) |
| `ChannelNotHeldTag` | *proposed:* Not joined | a channel not joined, on its Chats row (§6.4): a failed Join's posts, a channel left before the app's process last ended, or one left in this process and no longer remembered by it | not joined now; never "left", and nothing about whether it was ever joined; short in every language, since it is never cut (§7.3) |
| `ChannelNotHeldLine` / `ChannelNotHeldLineAs` | *proposed:* You are not in this channel. / {identity} is not in this channel. | in place of the composer of a channel not joined (§6.4), with Join at its end | not joined now; no claim that it was ever joined or left, or that it never was, since either can be true (rust-ui-dev-02's U1; STATE.md, A 2026-12-05) |
| `LeaveFailed` | Could not leave {channel}. Nothing was changed. | snackbar, with Try again: the store refused, the delete waited past its bound, or the counts could not be read (§7.3) | not left; nothing changed |
| `LeaveFailedMorePending` | *proposed:* Could not leave {channel}, because the posts waiting to be sent are no longer what you were shown. Nothing was changed. | snackbar, with Try again, which opens the Leave dialog again with the new counts (§7.3) | not left; nothing changed; why: the waiting posts are no longer what the dialog said (more of them, or one now sent at least once), so the person is asked again; true of both cases, and never claims more posts; no number, since the dialog shows it |
| `ChannelFromSettings` / `ChannelFromSettingsAs` | This channel is joined automatically, by this device's settings, so it cannot be left here. / This channel is joined for {identity} automatically, by this device's settings, so it cannot be left here. | a desired channel's Details | why there is no Leave |
| `ChannelNotJoinedNow` | Not joined now | a refused channel's Chats row, its second line (§8) | the join did not hold now |
| `ChannelNotJoinedLine` | Not joined now: {reason} | in place of the composer (§8) | not joined, why, and Try again |
| `ChannelNotJoinedReason` / `ChannelNotJoinedReasonAs` | This device could not join this channel. The join stays saved, and this device tries again the next time you connect. / This device could not join this channel. The join stays saved, and this device tries again the next time {identity} connects. | the `{reason}` of `ChannelNotJoinedLine` (§8) | not joined now; the join stays saved; it is tried again; no cause, no "nothing was saved"; never "kept", the word of kept posts |
| `IdentityRemoveLosesChannels` | The channels that {identity} has joined | identities §7's Remove dialog, an item of `IdentityRemoveLoses`, after its conversations (§12) | the identity's joins go; shown whatever their number, as the list's other items are |

## 10. Focus and keyboard

Identities §11's keys hold. Tab order:

| screen | Tab order |
|---|---|
| Join page | back arrow, title, `JoinAs` or §6.1's line, the field, the helper, the refusal when shown, Join or `JoinLimit` |
| Leave dialog | title, body, Cancel, Leave |
| a left channel | as a conversation, with `ChannelLeftLine` and Join again in the composer's place |
| a channel not joined (§6.4) | as a conversation, with `ChannelNotHeldLine` and Join in the composer's place |
| a refused channel's conversation | as a conversation, with `ChannelNotJoinedLine` and Try again in the composer's place |

**Focus table.** One row per case. The numbers are this note's.

| # | case | focus goes to | check |
|---|---|---|---|
| F1 | the Join page opens | the field; on `JoinLimit`, the title | keyboard, both layouts |
| F2 | a refusal or `JoinFailed` shows | the field, caret at the end, the refusal announced once | keyboard; desktop screen reader |
| F3 | Join runs | stays on Join, read as `Joining` | keyboard; desktop screen reader |
| F4 | Join done or already joined | the conversation's composer field | keyboard |
| F5 | §6.1's line replaces `JoinAs`, or goes, while the page is open | does not move; if Join had focus and becomes disabled, the field | keyboard, with the identity made to lose its lease |
| F6 | the Leave dialog opens / closes on Cancel | Cancel / the overflow button | keyboard |
| F7 | Leave done | Join again, at the end of `ChannelLeftLine` | keyboard |
| F8 | Join again, the not-joined line's Join (§6.4), or §8's Try again, done | the composer field | keyboard |
| F9 | Join again, the not-joined line's Join (§6.4), or §8's Try again, refused | stays on the button, the new reason announced once | keyboard; desktop screen reader |
| F10 | Try again of a snackbar of §7.3's "Leave failed" | after a store refusal or the bound: the conversation's header title while the Leave runs, `Leaving` announced once, then F7 when done or F13 when refused; after counts that could not be read, or after `LeaveFailedMorePending`: F6, the dialog's Cancel, when the dialog opens with the new counts, and F13 if the count fails again | keyboard, and the desktop screen reader for `Leaving`, with the store made to refuse once and then slow to answer, and Tab to the overflow and open it while the Leave runs: no Leave channel; with the count made to fail once; with a post added by the test build's `post` race while the dialog is open (9d) |
| F11 | the Join page closes with nothing changed (Back, Escape, the back arrow) | the Chats menu's button (`AppOptions`), the opener of the menu Join was chosen from | keyboard, both layouts |
| F12 | Leave runs (§7.2) | stays on Leave, read as `Leaving`; Tab does not reach the disabled Cancel | keyboard; desktop screen reader, with the store made slow to answer |
| F13 | Leave ends with `LeaveFailed` or `LeaveFailedMorePending`, or Leave channel is chosen and the counts cannot be read (no dialog) | the conversation's overflow button; the snackbar's Try again is reached as any snackbar's action | keyboard, with the store made to refuse the delete; with the count made to fail; with a post added by the test build's `post` race while the dialog is open (9d) |
| F14 | Join of a stored join the session does not hold (§5.1, step 4) | the Try again at the end of `ChannelNotJoinedLine` in the conversation that opens | keyboard, with acceptance 11b |
| F15 | a §7.3 "Leave failed" snackbar closes while its Try again has focus (its 2 minutes, swipe away, replaced, the app to the background) | the conversation's overflow button | keyboard, both layouts |
| F16 | a §7.3 "Leave failed" snackbar closes because the conversation was closed while its Try again had focus | the conversation's row on the Chats list, else the "Conversations" heading (look spec §5, "Back to Chats") | keyboard, narrow layout, with focus on Try again: on Android, the Back key or the navigation bar's Back button (the Back gesture is a touch and hides the ring, look spec §5); on the desktop, Escape, which closes the conversation as the conversation's back arrow does (identities §11). The wide layout has no way to close the conversation (there is no back arrow, and Back in that layout closes the app's window, and the snackbar closes with it), so this case does not occur in the wide layout. On the desktop, Escape does not yet close a conversation in the narrow layout (Escape reaches the back action only on card pages), so the desktop check is blocked, not failed, until that Escape is built |
| F17 | a notification is opened while a §7.3 "Leave failed" snackbar shows with focus on its Try again, and opening it no longer shows the conversation (§7.3) | a notification of the identity in front, when opening the notification shows that identity's Chats: the conversation's row on the Chats list, else the "Conversations" heading, as F16; a notification of another identity: identities F18; the summary that shows the switcher: identities F19 (the lock-screen entry is opened only after the screen turned off, which closed the snackbar: F15). Where the conversation stays shown, opening the notification does not close the snackbar, and focus stays on Try again | keyboard, on Android, with focus on Try again: the notification shade is pulled down (which is not the app going to the background, §7.3, so the snackbar stays), a post arrives while the shade is down and raises a notification, and that notification is then opened. In the narrow layout: once a notification of the identity in front, once one of another identity, and once the summary with news in two identities (the switcher shown). In the wide layout, one run with a notification of the identity in front: where the conversation stays shown, the snackbar and focus stay. The desktop has no system notification (identities §9), so this case does not occur there until a system notification is built |

TalkBack does not reach the app yet (identities §11), so the TalkBack
checks of these rows are blocked until it does. That is a
precondition, not a pass.

No gesture is added. The Hide swipe on a row is the one the swipe
note gives (§10), except that the row of a joined or configured
channel offers none (§5.3). Leave is never a swipe: a gesture that
ends the posts is one accidental move from an act the person cannot
undo.

## 11. Acceptance

"Two identities" means A, the first, and B, added. Each case is
observable on the running build, on the desktop and on Android.

1. Chats ⋮'s first item is Join a channel, with one identity held and
   with two.
2. Under B, Join `#test.one` (typed with its `#`, with a space at each
   end) shows `ConfirmJoined`, opens an empty conversation reading
   `ChannelNoPostsYet`, and puts the row on B's Chats. A's Chats has no
   such row, and A's session holds no join of it. After a restart, B's
   session has joined it, and A's has not.
3. Each grammar refusal of §5.1 shows its reason, writes nothing and
   sends nothing: `Test One` (`ChannelIdSpace`, at position 5), `.x`,
   129 characters (with the count), and 65 "é", which is refused with
   `ChannelIdChar` naming "é" at position 1 and never with
   `ChannelIdTooLong`.
   `ab` then "e" with a combining acute accent then `c` is refused
   with `ChannelIdChar` naming the accented "é" whole, at position 3;
   `ab` then U+200B then `c`, with `ChannelIdChar` naming `<U+200B>`
   at position 3; `ab` then a no-break space then `c`, with
   `ChannelIdChar` naming `<U+00A0>` at position 3, never a blank
   between the quotes and never `ChannelIdSpace`; `ab` then "a"
   followed by U+200D then `c`, with `ChannelIdChar` naming
   `a<U+200D>` at position 3.
2b. The list's order (§5.3). Under A, holding a configured channel
   `cfg.b` and a configured channel `cfg.a`, neither with a post, and
   a direct conversation whose one message is received and stays
   unread through the whole item (so the store keeps that message
   across each restart, RETENTION.md): Join `j.one`, then `j.two`.
   Chats lists `j.two`, `j.one`, the direct conversation (when its
   message is older than both Joins), then `cfg.a`, then `cfg.b`.
   After a restart the order is the same. A post arriving in `j.one`
   moves it to the top. The empty rows of `j.two`, `cfg.a` and `cfg.b`
   offer no Hide conversation in their overflow, and no swipe hides
   them. After `j.one`'s post is read and not kept, its overflow
   offers no Hide conversation, and no swipe hides it. A post then
   arrives in `cfg.a`, and `cfg.a` moves to the top, above `j.one`;
   `cfg.b` stays last. After that post is read and not kept, `cfg.a`'s
   overflow offers no Hide conversation either, and no swipe hides it.
   `cfg.a` still stands above `j.one`. After a restart, Chats lists
   `j.two`, `j.one`, the direct conversation, `cfg.a`, then `cfg.b`,
   as before the two posts: `cfg.a` again stands after every row that
   has a time. This item does not check the case where the session's
   bound drops a held post before a restart.
   Then: B leaves `k.one`, which holds an unread post older than every
   other row, and joins it again: `k.one` stands at the top. A joins
   `cfg.c`, then the configuration is made to name `cfg.c` and the
   client is restarted: `cfg.c`, with no post, stands at the time of
   A's Join, among the timed rows, not after them. In 11's state, the
   refused channel stands at the time of its Join.
4. Under A, with two identities held, Join of an id in
   `channels.desired` shows `AlreadyJoinedSettingsAs`, opens the
   conversation and writes no stored join; with A alone held, the same
   with `AlreadyJoinedSettings`. A Join under
   B of the
   same id joins it for B.
5. With B at 64 stored joins, the page opens with `JoinLimitAs`, and no call is
   made. A 65th Join from the command-line client is refused too.
6. With B off (or its lease withheld), the page shows the state's line
   and Join is disabled. Giving B the lease back enables Join, and
   focus does not move.
7. With `max_subscriptions` reached, a Join is refused with
   `JoinRefusedSession` and nothing is written. Within the next
   minute, A leaves one of its channels, freeing a place. A minute
   after the refusal, B's session still holds no join of the channel
   and B has no stored join of it: the client did not retry the join
   on its own.
8. With the store made to refuse the stored join's commit, `JoinFailed` shows,
   and the session holds no join of the channel afterwards. With the
   store refusing the commit in the same way, Join again on a left
   channel shows "Not joined:",
   then `JoinAgainFailed`, and never `JoinFailed`.
8b. With the store made to hold the stored join's commit until a post
   of the channel has been taken, and then to refuse the commit: after
   `JoinFailed`, the channel is in the identity's Chats with the post
   unread. The channel's row ends with `ChannelNotHeldTag`, its
   conversation shows `ChannelNotHeldLine` with Join, and its overflow
   offers no Leave. No stored join exists.
8c. A Join whose answer is lost while the session stays open (§6.4,
   first bullet). With the session made to apply the join and then to
   withhold its answer until the call's time-out has passed:
   `JoinFailed` shows under the field and Join is enabled. The session
   holds no join of the channel afterwards, and no stored join exists. The identity is still connected throughout: no
   §6.1 line shows on the page, and its other conversations' composers
   stay enabled. After a restart, the identity's session has not joined
   the channel. In a second pass, a post of the channel is taken while
   the answer is withheld: after `JoinFailed`, the channel is in the
   identity's Chats with the post unread, drawn as in 8b (the row ends
   with `ChannelNotHeldTag`, the conversation shows
   `ChannelNotHeldLine` with Join, and the overflow offers no Leave).
9. Leave under B: the dialog shows `LeaveKeepsUnread` and
   `LeaveKeepsKept` with B's unread and kept counts, `LeavePending`
   with the count of B's posts to the channel with no attempt behind
   them (absent when there are none; a post that may have reached the
   channel is counted in 9e), and, with read, not kept posts shown,
   `LeaveReadGoLater` and no `LeaveReadGo`. After Leave, B reads the
   last unread post and closes the conversation: the channel is no
   longer on B's list. A second run on a conversation holding only
   read, not kept posts shows `LeaveReadGo` and no `LeaveReadGoLater`, and after Leave and
   closing, the channel is not on B's list. After Leave, the unread and
   kept posts are still in the conversation, and the pending posts are
   gone from it and never reach a peer. A later post is stored nowhere
   for B, while A, which joined it too, takes it. The conversation
   shows `ChannelLeftLineAs` and Join again, with its read posts still
   shown until it is closed; after it is closed, the channel's Chats
   row is there only if something unread or kept remains. After a
   restart of the app's process (on Android, the app's, not only its
   service's), a left channel that still holds an unread or kept post is
   listed with `ChannelNotHeldTag`, never `ChannelLeftTag`, and its
   conversation shows `ChannelNotHeldLineAs` with Join, never
   `ChannelLeftLineAs` or Join again, and its overflow offers no
   Leave; one holding nothing unread or kept is not listed. On
   Android, recreating the window over the running process (a change
   of the app's language, for one) still shows `ChannelLeftTag` and
   `ChannelLeftLineAs`.
9c. Counts that cannot be read: with the store made to fail the count,
   Leave channel opens no dialog, `LeaveFailed` shows with Try again,
   focus is on the overflow button, and the stored join and the
   pending posts are unchanged. With the store well again, Try again
   opens the dialog with the counts, Cancel focused.
9d. More pending at the write: with the daemon stopped, so that nothing
   attempts a post, and the dialog open saying 1 pending post, a second
   post to the channel is added under B by the test build's `post` race
   (below), and Leave is chosen. `LeaveFailedMorePending` shows with Try
   again, never `LeaveFailed`, focus is on the overflow button, and
   nothing changed: the stored join stands, and both posts are pending.
   Try again opens the dialog with `LeavePending` saying 2. In a second
   run, one of two counted posts is sent before Leave is chosen: the
   Leave goes ahead, cancels the one that remains and shows
   `ConfirmLeft`. In a third run, with the daemon stopped as in the
   first, while the dialog is open and says 1 post under `LeavePending`
   and none under `LeavePendingMayHaveReached`, the test build's
   `attempt` race records that post's first attempt. The race writes
   the same record that a real attempt writes as its first step, and it
   sends nothing, so the post stays pending. Then Leave is chosen:
   `LeaveFailedMorePending` shows and nothing changed, as in the first
   run, and Try again opens
   the dialog with `LeavePendingMayHaveReached` saying 1 and no
   `LeavePending`. In a fourth run, the daemon is running, the test
   build's race is `post-held`, and a hold file is named, but the file
   does not exist yet. While the dialog is open and says 1 post under
   `LeavePending` and none under `LeavePendingMayHaveReached`, that
   post is sent (its attempt is confirmed, so it is no longer pending).
   Then, while the dialog stays open, the hold file is created, so that
   nothing attempts a post, and the race adds a second post under B,
   which the conversation shows. Then Leave is chosen: the Leave goes
   ahead and shows
   `ConfirmLeft`, never `LeaveFailedMorePending`. The second post,
   which the dialog never counted, is gone from the conversation at
   once, and no pending post of B to the channel remains. The second
   post never reaches a peer, not even after a restart (§7.2, the named
   limit).
   **How a post is added, or an attempt made, while the dialog is
   open.** The command-line client cannot add a post or record an
   attempt then: it is refused while the graphical client holds the
   profile's message store (exit 4, `lock` in
   `apps/human-cli/src/startup.rs`), and Android has no command line. On
   the desktop, the first, third and fourth runs, and F10's and F13's
   checks with a post added while the dialog is open, use the client
   built with its test hooks (`cargo build -p interweave-human-desktop
   --features test-hooks`). The client is started with
   `INTERWEAVE_TEST_LEAVE_RACE` set to the run's race
   (`crates/human/app-core/src/test_hooks.rs`). The race acts once in
   the process, right after the counts of the first Leave dialog are
   read, so that dialog shows the counts from before the race. The
   variable takes one of three values, and any other value does nothing.
   `post` adds one pending post of the dialog's identity to the channel
   (the first run, and F10's and F13's checks, with the daemon stopped).
   `attempt` records an attempt on a pending post of that identity to
   the channel: the oldest such post that holds no attempt yet (the
   third run). `post-held` adds a post as `post` does, but it waits
   until attempts are held: it adds the post at the first moment, after
   the counts are read, when the hold file exists (the fourth run).
   Attempts are held while the file that
   `INTERWEAVE_TEST_SEND_HOLD_FILE` names exists. While they are held,
   no post is attempted, neither a first attempt nor a retry, and an
   attempt that is already being sent still completes. On Android, the
   runs and checks that use a race on the desktop need more than these
   hooks: stopping the app's service, the daemon's counterpart there,
   ends what the window shows and refuses every command, including a
   Leave (`human-client-android.md`, A 2026-10-27). There they need a
   test build that also stops every attempt from a moment the test
   chooses, while the service is still running: in the first and third
   runs, from before the run's first post is written, so that no post
   of the run is ever attempted; in the fourth, after the counted post
   is sent. The debug APK has these hooks as adb broadcasts
   (rust-ui-dev-02's; `DebugHooks.kt` in
   `apps/human-android/android/app/src/debug/` gives each command in
   full): `LEAVE_RACE` with `--es race` and `post`, `attempt` or
   `post-held`, the races above; `HOLD_SENDS`, which holds every
   attempt while the service runs, as the hold file does on the
   desktop; and `RELEASE_SENDS`, which lifts the hold. They differ from
   the desktop's in three ways that a run must follow. A race is armed
   for the next Leave dialog, not once per process: a later arming
   replaces one that no dialog has taken yet, and a race not taken is
   gone when the app's process ends. The hold lasts across a restart of
   the service and of the app's process, until `RELEASE_SENDS` or until
   the app's data is cleared. And what each hook did is said in the
   app's log (logcat, tag `interweave`), in a line that begins
   `race hook: ` or `send hook: `, not on a standard error. When
   `HOLD_SENDS` is fired while the service runs but before any
   service start in the app's process has named the hold file, it
   holds nothing, and its line says so. The process keeps the hold
   file's name, so a service created later in the same process holds
   sends from its creation, under the name that an earlier start
   gave. When `HOLD_SENDS` is fired while no service runs, it reaches
   no receiver, holds nothing and logs nothing. On Android the first and
   third runs use
   `HOLD_SENDS` in place of the stopped daemon. It is fired with the
   service running and before the run's first post is written, and the
   run goes on only once the log says "send hook: pending posts are
   held". The race is armed before the dialog is opened, and the run
   counts only when the log says the race was armed. The fourth run
   arms `post-held` before the dialog is opened, with no hold; once the
   counted post has been sent while the dialog is open, `HOLD_SENDS` is
   fired, and the race adds the second post. A run whose dialog does
   not open saying 1 post under `LeavePending` is set up again, never
   counted as passed. Every check that a post is not sent "even after
   a restart" is made after `RELEASE_SENDS`, since a post that is still
   held proves nothing. Each run ends with `RELEASE_SENDS` and no race
   armed, so the next run starts with no hold. On the Pixel, the first
   and third runs passed on 2026-12-31, on the debug APK of
   `2de113446` (`apps/human-android/device-runs/2026-12-31-pixel-9a-leave-and-move-races.md`),
   except for one check in each: the focus on the overflow button after
   `LeaveFailedMorePending` is not run, and not passed. Only the debug
   trace named that focus, and no Tab or Shift+Tab checked it. On the
   Pixel, the fourth run was tried once, and its own steps did not set
   it up: with no hold, a post to a channel that no peer has joined is
   accepted at once, so the dialog opened with no pending count. The fourth run on Android is
   blocked, not passed, until a build can keep a counted post pending
   without holding the sends, and then let that post be sent while the
   dialog is open. The second run on Android is blocked for another
   reason, and is not run: this section gives it no Android method.
   What the second run would need is inferred, not shown: one of two
   counted posts sent while the other stays pending. In the Android
   runs, B's session stays held, so the session's leave follows the
   delete (§7.3); in the desktop runs B's session is held only in the two
   runs where the daemon is running: the second and the fourth. The
   person sees the same on both platforms: the dialog closes, and
   `ConfirmLeft` or `LeaveFailedMorePending` shows when the delete
   commits or is refused.
9e. A pending post that may have reached the channel: with one post
   whose attempt was made and not confirmed, and one with no attempt,
   the dialog shows `LeavePending` with 1 and
   `LeavePendingMayHaveReached` with 1, and nothing in it says the
   first is unsent. On the desktop, this first pass is set up with the
   test build's `attempt` race (9d, "How a post is added, or an attempt
   made"): with the daemon stopped, two posts are sent to the channel;
   the dialog is opened, saying 2 posts under `LeavePending`, and the
   race then records an attempt on the older post; Cancel is chosen, and
   the dialog is opened again. On Android, the first pass is set up in
   the same order, with `HOLD_SENDS` in place of the stopped daemon and
   `LEAVE_RACE` `attempt` in place of the variable, as 9d's Android
   runs are (9d, "How a post is added, or an attempt made"). After
   Leave, both posts are gone from the conversation at once, and no row
   shows a cancelled status. Neither is sent again, not even after a
   restart. On the Pixel, the first pass was run on 2026-12-31, in the
   same device run as 9d's first and third runs, and passed, except
   for "not even after a restart", which that run did not show: no
   peer had joined the channel to see a send, nothing read the app's
   store, and the empty Conversations list after the restart shows
   only that the channel was left. In a second pass, the first post's
   only attempt is known not to have left, and the post's row shows
   `Sending` or `NeedsAttention`: the dialog shows
   the post under `LeavePendingMayHaveReached`, as in the first pass,
   never under `LeavePending`, both before and after the app's process
   is restarted with the post still pending (§7.2, the named cost).
   This pass cannot use a post to a channel that no peer has joined:
   the build publishes such a post, and the post does not stay
   pending. On the desktop, the pass is set up in this order: the
   profile's `transport.limits.max_payload_bytes` is set to its
   lowest allowed value, 1,024 bytes; then the daemon is started, or
   restarted if it is already running, because it reads the profile
   only when it starts (`ProfileConfig::load` in
   `apps/transport-daemon/src/daemon.rs`; SIGHUP is a restart, not a
   reload); and only then is a post longer than 1,024 bytes sent. The
   client's own limit stays at the contract's ceiling
   (`MAX_PAYLOAD_BYTES`, `apps/human-desktop/src/ipc.rs`; on Android,
   `crates/human/android-platform/src/service.rs`). The post fits the
   client's limit, so the client sends it uncompressed (ADR-0050
   rule 4 compresses only a post larger than the client's limit) and
   makes the attempt; the transport refuses the attempt as too large
   before the post leaves, and the row shows `NeedsAttention`. On
   Android, the same setup is made on the debug build, in this order:
   the same profile value is written into the app's profile through
   `adb shell run-as`, with the file staying readable and writable by
   its owner alone; then the app's process is restarted; and only then
   is the post sent. In addition to this pass, the app-core test
   `a_channel_whose_post_never_left_is_left_its_post_told_as_may_have_reached`
   shows the same count, read from the attempt the post's row holds.
9f. The "Leave failed" snackbar: with nothing pressed, it closes at its
   timeout, 6 s after focus has left the span (between the control
   that held focus after the failure and Try again) while the pointer
   is off the snackbar; or, if focus stays in the span or the pointer
   stays on the snackbar, at 2 minutes (the swipe note §6); and when
   its Try again had focus, focus then goes to the
   conversation's overflow button. After it closes, Leave channel in
   the overflow opens the dialog as before.
9g. "Left" ends with a join (§7.3): after Leave under B, Join again
   succeeds, and the conversation shows the composer, its row has no
   `ChannelLeftTag`, and the overflow offers Leave channel. On Android,
   A leaves a channel in this process, and `channels.desired` is then
   changed to name it. The service is stopped and started while the
   app's process keeps running, and the channel is drawn as joined,
   with no `ChannelLeftTag`.
9a. Join again refused. The setup is as in 11, so that the result
   does not depend on whether a channel that two identities joined
   counts once. With two identities held, `max_subscriptions` is set
   to the number of distinct channels the device holds (each channel
   once, `channels.desired` included), and the transport is restarted
   so that the limit takes effect: on the desktop, the daemon and the
   client; on Android, the app, with its service stopped. Then, in one
   run of the app, B leaves a channel X that no other identity has
   joined and that holds an unread post, and A joins a channel Y that
   no identity holds, taking the place X freed. Join again on X under
   B shows, in place of `ChannelLeftLineAs`, "Not joined:" followed by
   `JoinRefusedSession`'s text, with no id between them, and writes
   nothing. After a restart of the app's process (on Android, the
   app's, not only its service's), X is still listed, since it holds an
   unread post, and is drawn as a channel not joined: Join on
   `ChannelNotHeldLineAs` shows, in its place, "Not joined:" followed
   by `JoinRefusedSession`'s text, and writes nothing.
9b. Leave held on the queue: with a command held ahead of Leave's
   delete on the facade's queue for more than 5 seconds, Leave ends
   with `LeaveFailed`, and nothing was changed: the stored join still
   stands and the conversation still shows its composer. The
   snackbar's Try again, with nothing held, then ends as Done (§7.3).
   In a second pass, the same `LeaveFailed` followed by a restart:
   the session joins the channel again.
10. A's desired channel has no Leave in its overflow, and its Details
    show `ChannelFromSettingsAs` (`ChannelFromSettings` with A alone
    held).
11. A stored join refused at a session's open. Setup: A and B join
    channels that no other identity has joined, so the case does not
    depend on whether a channel two identities joined counts once; B
    holds two or more; `max_subscriptions` is set
    to the number of all their channels minus one, and A's session
    opens before B's. Then exactly one of B's stored joins is refused:
    B's session opens, B's other channels work, that channel's Chats
    row reads `ChannelNotJoinedNow`, and its conversation shows
    `ChannelNotJoinedLine` with Try again, its reason
    `ChannelNotJoinedReasonAs` and never "Nothing was saved". A then
    leaves one of its channels, and Try again under B joins it, with
    no restart.
11b. In the state of 11, Join a channel under B with the same id: no
    call is made to the session, no `AlreadyJoined` shows, and no
    second stored join is written. The conversation opens with
    `ChannelNotJoinedLine` and focus on its Try again (F14).
12. Remove of B leaves no stored join of B's. The identity Remove dialog
    names "the channels it has joined" among what goes (§12), and
    names it too for an identity that has joined no channel.
12b. The tag (§7.3). On a narrow window, a left channel whose
    preview is longer than its line shows the whole of
    `ChannelLeftTag`, and only the preview is cut. In a right-to-left
    layout (Arabic, for one), the tag stands at the left of the
    preview. The desktop screen reader reads the row's preview, then
    the tag. The same for `ChannelNotHeldTag`.
13. Every row of §10's focus table, by its check.

## 12. What this note asks of other notes

- **Identities §7, Remove**: `IdentityRemoveLoses` gains "the channels
  it has joined" after its conversations. It is a fact of the rule
  (STATE.md: Remove deletes its stored joins), and the person should hear it
  before removing. Identities §7 and its §13 row now carry it, as
  `IdentityRemoveLosesChannels` ("The channels that {identity}
  has joined"), its own line after the conversations' (rust-ui-dev-02's
  U7, the key the build chose). It shows whatever the number of joins,
  none included, as the list's other items do: the list says what
  Remove deletes, and it reads nothing from the store to say it.
- **The replacement of an identity** (identity-key note §5):
  `human-client-ui.md` §13 says what the new identity takes. The rule
  says it takes none of the old identity's joins, and its confirmation
  says so: `KeyReplaceChannels`, added to identity-key §5.2 with its
  acceptance item 42 (§14, Q3). Where the first identity is replaced
  and `channels.desired` names a channel, the confirmation also says
  that afterwards the settings join those channels for no identity
  while the first identity is off, its session joining them again once
  it is turned on (ADR-0067 decision 5, A 2026-12-03; identity-key
  §5.4):
  `KeyReplaceDesired` with item 43 (architect-cto's INFO 01a239b9,
  point 1), built with the first identity's replacement.

## 13. Deliberately left out

- **The command-line client's join, leave and list.** The criterion
  asks them, and their shape is rust-ui-dev-02's. Its refusal reasons
  are §6's classes. Their lines and tokens are rust-ui-dev-02's to
  draft and this note's to place, as for the rename (rust-ui-dev-02's
  U9). They were sent (rust-ui-dev-02's REPLY 01a25e68), placed by
  this note's REPLY 01a25e6a, with two changes: a leave left
  unconfirmed no longer cites the person's word, and a finished leave
  says how many of its posts may already have arrived. They are built
  on PR #873, with `{p}` counting grapheme clusters from 1; the words
  had their language-culture pass there (01a25f6e).
- **`channels.desired`'s own refusal at the start.** It still closes
  the session as today. This note changes only stored joins. Whether a
  desired join should behave as §8 does is a change of what the product
  does, so it is architect-cto's to decide.
- **Discovering channels.** No list of channels to choose from exists,
  and none is designed: a ChannelId is a name the person is given.
- **Channel names, topics or icons.** A channel is its id.
- **Notifications** for a joined channel: identities §9, unchanged.

## 14. Questions

Each is asked of its owner by message, never decided here.

- **Q1 (answered):** every refused join reaches the client as
  `TransportError::Overloaded`, so the device's subscription limit
  cannot be told from another refusal (rust-ui-dev-02's REPLY
  01a23961). The one bound that STATE.md gives a text of its own is
  the 64 stored joins of one identity, not `max_subscriptions`, and a
  refusal of the session has one text that names no cause
  (architect-cto's INFO 01a23966, written into STATE.md in #821).
  §6.2 and §6.3 hold it.
- **Q2 (answered, architect-cto's REPLY to 01a23972):** a join whose
  answer is lost while the session lives is ended by the client, and
  the Join is refused, as where the commit fails (§6.4). STATE.md
  took it in #821.
- **Q3 (answered, the same REPLY):** the replacement confirmation says
  that the new identity joins none of the old one's channels, where
  the old identity holds at least one stored join
  (`KeyReplaceChannels`, identity-key note §5.2, built with the join),
  and, for the first identity with `channels.desired` naming a
  channel, `KeyReplaceDesired` (INFO 01a239b9, point 1).
- **Q4 (answered by STATE.md and the same REPLY):** a
  first identity's stored join of a channel the configuration names
  stays, offers no Leave while the configuration names it, and holds
  the join from the client's next start at which it no longer does
  (§7.1). The configuration is read at the client's start (§7.1: the
  process's on the desktop and the command line, the service's on
  Android); STATE.md took the ruling in #821, having said "the
  session's next open" before it.
