# Join and Leave a channel, per identity — desktop and Android

Status: proposal, 2026-12-03. Asked by architect-cto (REQUEST
01a2394a, job j238). The rule is STATE.md's paragraph "An identity's
joined channels" (A 2026-12-03, written at 75a3ab950 on architect-cto's
open #820), and the criterion is the `human-client-ui.md` §13 bullet
that came with it. This note places the two controls and what the
person is told. It does not restate the rule: where this note and the
rule differ, the rule governs, and the difference is a defect of this
note.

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
  join closes the session, and the person sees the generic
  `StartRefused` notice. Nothing calls `leave`.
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
  identity's joins** (identities §4). The device's subscription limit
  (§6.3) is the one exception. It is the device's, and its text names
  no identity.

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
left keeps **Join again** (§7.3), which is the same act for that one
ChannelId.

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
   in the code font, then the reason. The reason is one of
   `ChannelIdTooLong` (more than 128 characters, with the count),
   `ChannelIdFirst` (its first character is not a letter or a digit),
   or `ChannelIdChar`, which names the first character that is not
   allowed, quoted, with its position. A space inside the id is such a
   character and is named as "a space", not as an invisible quote.
4. **Already joined by this identity**: it has a row for the id, or it
   is the first identity and `channels.desired` holds the id. This is
   answered as joined, and nothing is written (STATE.md). The page
   closes, the channel's conversation opens, and the snackbar
   `AlreadyJoined` shows.
5. **This identity has 64 rows**: §6.2. In practice the page shows
   this before the person types (§6.2), so this check catches only a
   race with another window or the command-line client.
6. **The identity in front holds no session**: §6.1.

Only an id that passes 1 to 6 is sent to the session.

### 5.2 While the Join runs

From the press until the session answers, and the store commits the
row on that answer:

- Join shows a progress indicator inside itself and is inert. A second
  press does nothing. Its accessible name is `Joining`
  ("Joining {channel}").
- The field is read-only and keeps its text.
- Back, Escape, the back arrow and a tap outside the dialog do nothing,
  as in identities §7, "While Remove runs". A Join cannot be called back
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

**A channel with no posts is still a row.** This holds for every
channel the identity in front has joined, `channels.desired` included.
Today a channel shows only once something of it is held. The person
needs to see that the Join took effect, and an empty channel would
otherwise look like a Join that did nothing.

## 6. When a Join is refused

Each refusal is shown on the Join page, under the field, with the
`JoinRefusedLead`, id, reason shape of §5.1, step 3. The field keeps
its text, and focus goes to the field with the caret at the end (§8,
F2). Nothing is written in any case of this section.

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
refuses before asking (STATE.md), and the reason is `JoinNoSession`:
the identity is not connected now, and the person can try again when it
is.

**Alternative named:** hide Join a channel from the menu while no
session is held. Rejected: a menu item that comes and goes teaches
nothing, while a page that says why Join waits does.

### 6.2 The identity's 64 joins

When the identity in front already has 64 rows, the page opens with
`JoinLimit` in place of Join. The line says that this identity has
joined as many channels as one identity can, and that leaving one lets
it join another. The field and the helper still show, so that the page
looks the same and the person can see what the act would be. This is
the pattern of `IdentityLimit` on the add form (identities §6.2).
`channels.desired` joins are not rows and do not count (STATE.md), so
the first identity can show more than 64 channels and still meet this
line. The line therefore says "as many as one identity can join" and
gives no number. A 65th Join that a race lets through to §5.1, step 5
is refused with the same text, under the field.

### 6.3 The session refuses

The session answers the join with a refusal. Two reasons are told
apart:

- **The device's subscription limit** (the profile's
  `transport.limits.max_subscriptions`, the runtime's
  `TooManySubscriptions`): `JoinRefusedDeviceLimit`. This device has
  joined as many channels as it can, for all its identities together.
  The text names no identity and no other channel (§3).
- **Any other refusal**: `JoinRefusedSession`. This device refused to
  join the channel, and nothing was saved.

No Try again is offered. The field keeps its text, and pressing Join
again is the retry. Which `TransportError` the runtime answers for
each reason is not on `main` (`TransportError` has no subscription
variant). It is asked in §14, Q1. Until it is answered, every refusal
shows `JoinRefusedSession`, which is true of each.

### 6.4 No answer, or a row that could not be written

- **The session's answer never came** (the call's time-out, the session
  lost during the call): the person is told `JoinFailed`: not joined,
  nothing was saved, and Join can be pressed again. No row was written,
  so no session that opens later joins the channel. The case in which
  the session holds the join while the client has no row is the
  rule's, asked in §14, Q2.
- **The session joined, and the store could not commit the row**: the
  client ends the session's join, so that nothing holds a join that no
  row stands for. The person is told `JoinFailed`, as above. If the
  store cannot commit because the device cannot store new messages,
  identities §5.2's `StorageDegraded` notice is the one that speaks,
  and the page shows §6.1's line.

## 7. Leave

### 7.1 Where Leave stands

**Leave channel** (`LeaveChannel`) is the last item of a channel
conversation's overflow (⋮, "More options"), after Details. It is not
offered (the item is absent, not disabled) when:

- the channel is a `channels.desired` join of the first identity. Those
  joins are the configuration's (STATE.md). The channel's Details then
  carry `ChannelFromSettings`: this device's settings join this
  channel for {identity}, and it cannot be left here. This holds even
  when a row of the first identity also names the channel (§14, Q4).
- the identity has already left the channel (§7.3).

A direct conversation's overflow never shows Leave.

### 7.2 The Leave dialog

Leave opens a dialog. It does not leave at once with an undo:

- **Title**: `LeaveTitle` ("Leave {channel}?").
- **Body**, in this order:
  - `LeaveBody` or, with two or more identities held, `LeaveBodyAs`:
    {identity} stops receiving this channel's posts. Posts sent while
    it is away are never received, even if it joins again.
  - `LeaveKeeps`, shown only when the conversation holds an unread or a
    kept post (from the store, counted at the moment the dialog
    opens): the unread and kept posts stay in this conversation until
    they are read or no longer kept. With `{count}` unread and
    `{count}` kept, each count shown only when it is not zero.
  - `LeaveOthers`, shown only with two or more identities held: the
    person's other identities are not changed. It names none of them,
    and it says nothing of whether they joined (§3).
- **Cancel** first, with first focus. **Leave** filled, in the `error`
  role.

**Alternative named:** leave at once, with an Undo snackbar that joins
again. Rejected. The undo would not restore what Leave ended: posts
that arrive between the two acts are never received, and the join
again can be refused (§6.3) after the leave freed nothing for it. An
Undo that might fail and that cannot bring back what was missed is
not a way back. So the consequence is stated before the act instead
(the request's item 4).

### 7.3 What Leave does, and what the conversation shows after

Leave deletes the row, then ends the session's join (STATE.md). With
no session held, deleting the row is the whole act, and Leave works.

- **Done**: the dialog closes, and the snackbar `ConfirmLeft`
  ("Left {channel}"), with no action, shows and is announced politely.
  The conversation stays open as it was. In place of the composer, the
  line `ChannelLeftLine` says that {identity} has left the channel, with
  **Join again** (`JoinAgain`) at its end. Join again runs §5.1 from
  step 4 for this ChannelId, with §5.2's feedback in the button and the
  refusals of §6 shown in that line in place of `ChannelLeftLine`.
- **On Chats**, the conversation's row stays for as long as it holds
  anything the person can still see: unread or kept posts in the store,
  or posts that this session showed (identities §5.4: what the person
  can find does not vanish within the session). Its second line ends
  with `ChannelLeftTag` ("Left") in words, never by an icon alone. At
  the next start, a left channel with nothing unread and nothing kept
  has no row (RETENTION.md: nothing of it is stored). Hide conversation
  works on it as on any row.
- **Leave failed**, because the store could not delete the row: the
  dialog closes, and the snackbar `LeaveFailed` says that the channel
  was not left and nothing changed, with **Try again**. If the row was
  deleted and the session's leave then fails, the person is told that
  the channel was left, which is true from that point on: the store
  stores no later post for an identity that has no row (STATE.md), and
  the session's join ends with the session. Showing that is the model's
  part, and acceptance 9 checks it.

## 8. A stored join refused as a session opens

When an identity's session opens, it joins that identity's rows. A row
whose join is refused stays a row, and the refusal is shown (STATE.md).
The session stays open for everything else. One refused channel never
closes the session, unlike `channels.desired` today, which is unchanged
here (§13).

The refusal is shown where it matters, on that channel, under the
identity whose row it is:

- **On Chats**, the channel's row reads `ChannelNotJoinedNow` as its
  second line, in place of the preview, in words. The row is still
  ordered by its last post.
- **In the conversation**, `ChannelNotJoinedLine` stands in place of
  the composer, with **Try again** (`TryAgain`) at its end. The line
  gives the reason: `JoinRefusedDeviceLimit`'s cause, when §6.3 can tell
  it, else `JoinRefusedSession`'s. Try again asks the session to join
  this one channel again, with §5.2's feedback in the button. Done: the
  composer comes back, and `ConfirmJoined` shows. Refused again: the
  line stays, and its reason is read again by the screen reader.
- **Nothing is announced at the start**, and no notice names the
  refusal across the app. The person meets the refusal on the channel,
  which is where it changes what the person can do.
- **Leave stays offered** on such a row, with the same dialog (§7.2).
  Leaving is how the person makes room for another join.
- A later open of the session tries every row again. A row refused at
  one open and joined at the next shows nothing of the earlier refusal.
- The identity not in front shows nothing until it is in front
  (identities §4).

## 9. Strings

Keys are suggestions; rust-ui-dev names them. The text column is a
proposal; language-culture-en writes it. `{channel}` is the ChannelId
as Chats draws it, `#` included, in an isolated left-to-right run.
`{identity}` and `{count}` are identities §13's. An `As` key is the
form shown with two or more identities held.

| key | proposed text | where | must say |
|---|---|---|---|
| `JoinChannelTitle` | Join a channel | Chats menu item; the page's title | the act, as a verb |
| `JoinAs` | You are joining as {identity}. | under the title (N15) | which identity joins |
| `ChannelIdField` | Channel ID | the field's label | the thing to type |
| `ChannelIdHelp` | Letters, digits and . _ : / - , starting with a letter or digit. Capital letters count. | under the field | what a channel ID may hold; that case matters; not the byte limit |
| `JoinAction` | Join | the page's primary | the act |
| `JoinClose` | Close | back arrow's accessible name | closes without joining |
| `Joining` | Joining {channel} | Join's accessible name while it runs | that it is under way |
| `ChannelIdNeeded` | Type a channel ID. | under the field | the field is empty |
| `JoinRefusedLead` | Not joined: | first of the three refusal texts | nothing was joined |
| `ChannelIdTooLong` | A channel ID has at most 128 characters. This one has {count}. | refusal reason | the limit and the count |
| `ChannelIdFirst` | A channel ID starts with a letter or a digit. | refusal reason | what the first character must be |
| `ChannelIdChar` | "{char}" at position {count} is not allowed in a channel ID. | refusal reason; a space is named in words | which character, and where |
| `AlreadyJoined` / `AlreadyJoinedAs` | You have already joined {channel}. / {identity} has already joined {channel}. | snackbar | nothing new was done; it is joined |
| `JoinNoSession` | {identity} is not connected now. Try again when it is. | refusal reason (§6.1) | not connected now; nothing was joined |
| `JoinLimit` / `JoinLimitAs` | You have joined as many channels as you can. Leave one to join another. / {identity} has joined as many channels as one identity can. Leave one to join another. | in place of Join (§6.2) | the limit is this identity's; leaving one frees room; no number |
| `JoinRefusedDeviceLimit` | This device has joined as many channels as it can, for all your identities. | refusal reason (§6.3, §8) | the limit is the device's, across identities; names no identity |
| `JoinRefusedSession` | This device could not join the channel. Nothing was saved. | refusal reason (§6.3, §8) | refused; nothing saved |
| `JoinFailed` | Not joined. Nothing was saved. Choose Join to try again. | under the field (§6.4) | not joined; nothing saved; Join again is safe |
| `ConfirmJoined` | Joined {channel} | snackbar | it worked |
| `ChannelNoPostsYet` | No posts yet | an empty channel's row and conversation | joined, nothing yet; not an error |
| `LeaveChannel` | Leave channel | overflow item | the act |
| `LeaveTitle` | Leave {channel}? | dialog title | which channel |
| `LeaveBody` / `LeaveBodyAs` | You will stop receiving posts in this channel. Posts sent while you are away are not received, even if you join again. / {identity} will stop … | dialog body | posts stop; missed posts never come, even after a rejoin |
| `LeaveKeeps` | The {count} unread and {count} kept posts stay here until you read them or stop keeping them. | dialog body, only when not zero; each count only when not zero | unread and kept stay, and until when |
| `LeaveOthers` | Your other identities are not changed. | dialog body, two or more identities | the others are not changed; names none |
| `LeaveAction` | Leave | dialog primary | the act |
| `ConfirmLeft` | Left {channel} | snackbar | it worked |
| `ChannelLeftLine` | {identity} has left this channel. / You have left this channel. | in place of the composer | left; no posting |
| `JoinAgain` | Join again | at the end of `ChannelLeftLine` | joins this channel again |
| `ChannelLeftTag` | Left | a left channel's Chats row | left, in words |
| `LeaveFailed` | Could not leave {channel}. Nothing was changed. | snackbar, with Try again | not left; nothing changed |
| `ChannelFromSettings` | This device's settings join this channel for {identity}. It cannot be left here. | a desired channel's Details | why there is no Leave |
| `ChannelNotJoinedNow` | Not joined now | a refused row's second line (§8) | the join did not hold now |
| `ChannelNotJoinedLine` | Not joined now: {reason} | in place of the composer (§8) | not joined, why, and Try again |

## 10. Focus and keyboard

Identities §11's keys hold. Tab order:

| screen | Tab order |
|---|---|
| Join page | back arrow, title, `JoinAs` or §6.1's line, the field, the helper, the refusal when shown, Join or `JoinLimit` |
| Leave dialog | title, body, Cancel, Leave |
| a left channel | as a conversation, with `ChannelLeftLine` and Join again in the composer's place |
| a refused row's conversation | as a conversation, with `ChannelNotJoinedLine` and Try again in the composer's place |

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
| F8 | Join again, or §8's Try again, done | the composer field | keyboard |
| F9 | Join again, or §8's Try again, refused | stays on the button, the new reason announced once | keyboard; desktop screen reader |
| F10 | `LeaveFailed`'s Try again | as Leave from the dialog: F7 when done | keyboard |

TalkBack does not reach the app yet (identities §11), so the TalkBack
checks of these rows are blocked until it does. That is a
precondition, not a pass.

No gesture is added. The swipe Hide on a row is unchanged, and Leave is
never a swipe: a gesture that ends the posts is one accidental move
from an act the person cannot undo.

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
   sends nothing: `Test One` (names the space, at position 5), `.x`,
   and 129 characters (with the count).
4. Under A, Join of an id in `channels.desired` shows `AlreadyJoined`,
   opens the conversation and writes no row. A Join under B of the
   same id joins it for B.
5. With B at 64 rows, the page opens with `JoinLimitAs`, and no call is
   made. A 65th Join from the command-line client is refused too.
6. With B off (or its lease withheld), the page shows the state's line
   and Join is disabled. Giving B the lease back enables Join, and
   focus does not move.
7. With `max_subscriptions` reached, a Join is refused with
   `JoinRefusedDeviceLimit` once Q1 is answered (`JoinRefusedSession`
   before), and nothing is written.
8. With the store made to refuse the row's commit, `JoinFailed` shows,
   and the session holds no join of the channel afterwards.
9. Leave under B: the dialog shows `LeaveKeeps` with B's unread and
   kept counts. After Leave, those posts are still in the conversation.
   A later post is stored nowhere for B, while A, which joined it too,
   takes it. The conversation shows `ChannelLeftLine` and Join again.
   After a restart, the row is there only if something unread or kept
   remains.
10. A's desired channel has no Leave in its overflow, and its Details
    show `ChannelFromSettings`.
11. A row refused at a session's open (made with B's row past
    `max_subscriptions`): the session opens, B's other channels work,
    the row reads `ChannelNotJoinedNow`, and the conversation shows
    `ChannelNotJoinedLine` with Try again. Raising the limit and
    pressing Try again joins it.
12. Remove of B leaves no row of B's joins. The identity Remove dialog
    names "the channels it joined" among what goes (§12).
13. Every row of §10's focus table, by its check.

## 12. What this note asks of other notes

- **Identities §7, Remove**: `IdentityRemoveLoses` gains "the channels
  it joined" after its conversations. It is a fact of the rule
  (STATE.md: Remove deletes the rows), and the person should hear it
  before removing. This note proposes the line. The change to
  identities §7 follows in a later commit to that note.
- **The replacement of an identity** (identity-key note §5):
  `human-client-ui.md` §13 says what the new identity takes. The rule
  says it takes none of the old identity's joins. Whether its
  confirmation must say so is asked in §14, Q3.

## 13. Deliberately left out

- **The command-line client's join, leave and list.** The criterion
  asks them, and their shape is rust-ui-dev-02's. Its refusal reasons
  are §6's classes.
- **`channels.desired`'s own refusal at the start.** It still closes
  the session as today. This note changes only stored rows. Whether a
  desired join should behave as §8 does is a change of what the product
  does, so it is architect-cto's to decide.
- **Discovering channels.** No list of channels to choose from exists,
  and none is designed: a ChannelId is a name the person is given.
- **Channel names, topics or icons.** A channel is its id.
- **Notifications** for a joined channel: identities §9, unchanged.

## 14. Questions

Each is asked of its owner by message, never decided here.

- **Q1 (rust-ui-dev-02):** which `TransportError` does a refused join
  carry for `TooManySubscriptions`, and for any other reason? §6.3
  needs the two told apart. Until then every refusal shows
  `JoinRefusedSession`.
- **Q2 (architect-cto, the rule):** a join whose answer is lost while
  the session lives may leave the session holding a join with no row.
  STATE.md says the row is committed on the answer and stored posts
  follow rows. Should the client end such a join (leave on a
  time-out), so that what the person was told ("not joined") is what
  holds? §6.4 assumes so.
- **Q3 (architect-cto):** should the replacement confirmation of an
  identity say that the new identity joins none of the old one's
  channels? The person loses those joins with no word today.
- **Q4 (architect-cto):** a first identity's row for a channel that
  `channels.desired` gains later: is it kept, deleted, or ignored? §7.1
  offers no Leave either way. If it is kept, a later removal from
  `channels.desired` would bring Leave back for it.
- **Q5 (architect-cto):** does a channel that two identities joined
  count once or twice against `max_subscriptions`? The wording of
  `JoinRefusedDeviceLimit` ("for all your identities") holds either
  way, but advice about which channel to leave would not, so the text
  gives none.
