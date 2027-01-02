# The Android client's look — Material 3, in InterWeave's colours

Status: specification for rust-ui-dev to build (`crates/human/ui-slint`,
`crates/human/ui-model` where a screen needs data it lacks,
`apps/human-android`). Written by ux-designer, 2026-10-16. It answers to
`architecture/docs/architecture/human-client-ui.md`. Where the two
disagree, that one wins and this file is wrong. The swipe actions follow
`design/2026-10-16-message-swipe.md`; this file changes how they look,
never what they do.

## 1. What the owner asked, and how it was read

The owner, in their words (2026-10-16):

> improve a bit that ux with colours - look like a prebeta not like an
> android application

Read as: the app should look and behave like an Android app a person
already knows. That means Material 3 components (top app bar, list
items, menus, a snackbar, a rounded text field), arranged the way
Android messengers arrange them, and a colour scheme instead of grey
boxes with outlines. The words, the screens' content, and every action
stay as they are, apart from the owner's three choices below.

The owner saw a mockup of this direction (published as a page on
2026-10-16, "InterWeave Android Look") and chose, on 2026-10-16:

| question | owner's choice |
|---|---|
| messages as bubbles, or full-width rows restyled | bubbles |
| an avatar per conversation, made from the peer id | id avatars |
| the Chats subtitle: the last message, or "Direct conversation" | the last message |

## 2. The person's goal

A person opening InterWeave on their phone wants to see at once which
conversations have something new, open one, tell their own messages
from the other side's, and act on a message, with the habits they bring
from every other messenger. Today every surface is the same grey, every
control is a thin outlined box, and the screen's structure has to be
read rather than seen.

## 3. Colour

The scheme is built from the icon's palette (`assets/README.md`: navy
`#232c63`, teal `#2ec4b6`, amber `#ffb547`). Teal is the primary colour,
amber marks what is new, and the dark scheme's surfaces are a navy-tinted
near-black. Colour and icons are brand-comms's. That role has no holder
placed in this repository yet, so, as the remit says, this spec names
the roles and the contrast each must hold, and rust-ui-dev adds them to
`Palette` in `app.slint`. The values are proposals, measured to meet
those contrasts: rust-ui-dev or a later brand-comms holder may change a
value if every pair it is in still meets its need in the table below.

Each role exists in both schemes; the platform's dark or light setting
picks one, as `Palette.dark` does today.

| role | used for | dark | light |
|---|---|---|---|
| `surface` | the window's background | `#11152a` | `#f8f9ff` |
| `surface-container` | the Chats pane on a wide screen, banners | `#171c33` | `#eef0fa` |
| `surface-container-high` | a received bubble, the text field | `#232a47` | `#e6e9f5` |
| `on-surface` | text on any surface | `#e3e6f3` | `#161b2e` |
| `on-surface-variant` | secondary text: times, statuses, subtitles | `#b9bfd6` | `#4a5068` |
| `outline` | outlined field borders | `#6b7396` | `#767c95` |
| `primary` | Send, the focus ring, links, icons in menu items | `#5fdccd` | `#006a61` |
| `on-primary` | text and icons on `primary` | `#00201d` | `#ffffff` |
| `primary-container` | a sent bubble, the selected conversation, a tonal button (add-a-peer §5.1, §5.2) | `#004d46` | `#9ff2e5` |
| `on-primary-container` | text on `primary-container` | `#b8fff4` | `#00201d` |
| `tertiary` | the unread badge | `#ffb547` | `#ffb547` |
| `on-tertiary` | the badge's number | `#2a1800` | `#2a1800` |
| `unread-dot` | the unread dot beside a status | `#ffb547` | `#7c5200` |
| `inverse-surface` | the snackbar | `#e3e6f3` | `#2a3050` |
| `inverse-on-surface` | the snackbar's text | `#2a3050` | `#eef0fb` |
| `inverse-primary` | the snackbar's Undo | `#006a61` | `#5fdccd` |
| `error` | refused text, today's `refused-text` | `#ffb4ab` | `#ba1a1a` |
| `focus-ring-on-inverse` | the focus ring on the snackbar | `#006a61` | `#5fdccd` |
| `focus-ring-on-notice` | the focus ring on a notice banner | `#006a61` | `#006a61` |

The swipe roles (`swipe-keep`, `swipe-remove`, `swipe-retry`,
`swipe-on-fill`) keep their values and their rules (swipe spec §7).
`swipe-neutral` must hold 3:1 against the row's own background (swipe
spec §7), and that background is now a bubble or the selected
conversation, not only `surface`. Today's `#707070` measures 2.84 on a
received bubble and 1.97 on a sent one in dark. So in dark it becomes
`#9aa1bb`, and its icon and label take a new role, `swipe-on-neutral`
(`#11152a`), since white on that grey would fail. Light keeps `#707070`
with white. This narrows swipe spec §7's single `swipe-on-fill` for the
neutral fill in dark; the swipe spec follows when it is next changed. `notice-background` and `notice-text` keep theirs too:
the storage notice must stand out from everything else on screen.

**Contrast**, measured with WCAG 2.2's formula (dark, then light):

| pair | need | dark | light |
|---|---|---|---|
| `on-surface` on `surface` | 4.5 | 14.5 | 16.2 |
| `on-surface-variant` on `surface` | 4.5 | 9.9 | 7.6 |
| `on-surface` on `surface-container-high` | 4.5 | 11.3 | 14.1 |
| `on-surface-variant` on `surface-container-high` | 4.5 | 7.7 | 6.6 |
| `on-surface-variant` on `surface-container` (the wide-screen pane) | 4.5 | 9.2 | 7.0 |
| `on-surface-variant` on `primary-container` (status, time, reply line in a sent bubble) | 4.5 | 5.3 | 6.2 |
| `on-surface` on `primary-container` (the selected row's name) | 4.5 | 7.9 | 13.3 |
| `error` on `primary-container` (a failed send's words) | 4.5 | 5.8 | 5.0 |
| `on-primary-container` on `primary-container` | 4.5 | 8.7 | 13.3 |
| `on-primary` on `primary` | 4.5 | 10.3 | 6.5 |
| `primary` as text or ring on `surface` | 4.5 | 10.8 | 6.2 |
| `primary` ring on `surface-container-high` | 3 | 8.4 | 5.4 |
| `primary` as a channel author's text on `surface-container-high` | 4.5 | 8.4 | 5.4 |
| `on-primary-container` as link text on `primary-container` | 4.5 | 8.7 | 13.3 |
| `on-surface` code text on `surface` | 4.5 | 14.5 | 16.2 |
| `primary` ring on `primary-container` | 3 | 5.9 | 5.0 |
| `primary` selection bar on `primary-container` | 3 | 5.9 | 5.0 |
| `primary` ring on `surface-container` | 3 | 10.1 | 5.7 |
| `focus-ring-on-inverse` on `inverse-surface` | 3 | 5.2 | 7.7 |
| `focus-ring-on-notice` on `notice-background` | 3 | 5.9 | 5.9 |
| `on-tertiary` on `tertiary` | 4.5 | 9.7 | 9.7 |
| `unread-dot` on `surface-container-high` / `primary-container` (in a bubble) | 3 | 8.0 / 5.6 | 5.7 / 5.3 |
| `inverse-on-surface` on `inverse-surface` | 4.5 | 10.3 | 11.3 |
| `inverse-primary` on `inverse-surface` | 4.5 | 5.2 | 7.7 |
| `error` on `surface` | 4.5 | 10.6 | 6.2 |
| `outline` on `surface` (an outlined field's edge) | 3 | 3.9 | 3.9 |
| `swipe-neutral` on `surface` (swipe spec §7) | 3 | 7.0 | 4.7 |
| `swipe-neutral` on `surface-container` | 3 | 6.6 | 4.4 |
| `swipe-neutral` on `surface-container-high` (a received bubble) | 3 | 5.5 | 4.1 |
| `swipe-neutral` on `primary-container` (a sent bubble, the selection) | 3 | 3.8 | 3.9 |
| `swipe-on-neutral` (dark) or white (light) on `swipe-neutral` | 4.5 | 7.0 | 5.0 |

Colour is never the only sign of anything. Unread is a number and a
bold name as well as amber. Sent and received differ by side as well as
fill. A status has its words beside its icon.

## 4. Type

The platform's sans-serif (Roboto on the Pixel), in Material 3's scale.
Sizes are in sp, so they follow the system's font size:

| style | size / line | weight | used for |
|---|---|---|---|
| title large | 22 / 28 | regular | the Chats app bar's title |
| title medium | 16 / 24 | medium | a conversation's name in its app bar |
| title small | 14 / 20 | medium | a channel message's author (§6) |
| body large | 16 / 24 | regular | a conversation's name in the list; message text |
| body medium | 14 / 20 | regular | the list's subtitle (last message); Chats' connectivity subtitle (Android review F7) |
| label large | 14 / 20 | medium | menu items, buttons, the snackbar's Undo; an avatar's letters, up to their limit (§5.1) |
| body small | 12 / 16 | regular | times, statuses |
| markdown heading, level 1 / 2 / 3 and below | 20 / 28, 18 / 24, 16 / 24 | bold | headings inside a message |
| table header | as body large | bold | a table's header row inside a message |
| code | 14 / 20 | regular, the code font | code lines inside a message |

Today `app.slint` sets 12px, 14px (message text) and 16px, and
markdown headings from 14px up to 22px; whether they follow the system
font size was not checked. Every size here follows it, up to
200 % (§8), except an avatar's letters, which stop at their circle's
limit (§5.1).

## 5. The Chats screen

From the top:

- **Top app bar**, 64 dp: the title "Conversations" on the left, and
  under it the device's connectivity as a one-line subtitle with its
  icon (Android review F7). On the right an overflow button (⋮,
  labelled `AppOptions`, never "More options") whose menu holds
  "Trust" (Android review F12). It replaces today's full-width outlined
  button at the bottom of the list, and the shield of an earlier
  revision. The menu opens with focus on its first item; Escape, Back
  or a tap outside closes it with focus back on ⋮. "Trust" opens Trust
  with focus on its title, and Back from Trust returns focus to ⋮.
- **Back to Chats** (a narrow window, which shows Chats and a
  conversation one at a time). When the person leaves a conversation
  for Chats (with the conversation's back arrow, Android's Back or, on
  the desktop, Escape), or when opening a notification of the identity
  in front shows that identity's Chats over the open conversation
  (Android; `design/2026-11-04-identities.md` §9), focus goes to that
  conversation's row on the Chats list, scrolled into view. Focus goes
  to the row where the list shows it when the person comes back: while
  the conversation was open, a message that arrived in another
  conversation may have moved the row. The person goes on from where
  they were in the list, and a person who uses a keyboard or switch
  access does not start again from the top of the list (WCAG 2.4.3,
  focus order). This placement holds whichever control in the
  conversation had focus. It also holds when no control had focus, and
  when a touch in the app hid the ring (for example, a touch on the
  back arrow): the row takes focus all the same. Wherever focus goes,
  its ring follows §7, which ties the ring to keyboard use: the ring is drawn on the row when a
  ring was drawn as the person left, however they left (the back
  arrow by Enter, Android's Back key or the navigation bar's Back
  button, or a notification opened), and it is not drawn when no ring
  was drawn, as after a touch in the app, because a touch hides the
  ring (Android review F5). There are two exceptions to "however they
  left". The first is a press on the
  back arrow that the app itself receives, by a finger or by a mouse or trackpad, on the phone or on
  the desktop: it counts as a touch in the app, so the ring is not drawn
  after it, even when another control, such as the snackbar's Undo,
  showed its ring until the press. The press is the person's most
  recent input, and Android's touch mode hides focus after a touch in
  the same way. The second is Android's Back gesture: it starts as a
  touch in the app, which the system stops sending to the app once it
  sees a gesture, so the gesture hides the ring as any touch does (§7),
  and the ring is not drawn after it. Android's own apps are expected to
  hide focus after the Back gesture, as this app does, since Android
  enters touch mode as a touch goes down, before the system stops
  sending it (rust-ui-dev-01's reading of Android's source, message
  01a27976). That expectation is a hypothesis, which acceptance 13
  checks on the phone. Every other way of leaving keeps the rule above:
  Enter
  on the back arrow; a screen reader's activate on it (TalkBack's
  double tap, Orca's activate), which counts as Enter, because the
  person moved focus to the arrow first, as
  `design/2026-10-19-android-identity.md` §8 says of a key; Android's
  Back key and the navigation bar's Back button, which reach the app
  as Back, not as a touch on its window; and a
  notification opened. After any of these,
  the ring is drawn when a ring was drawn as the person left, and it
  is not drawn when none was. If the conversation
  has no row on Chats when the person comes back, focus goes to the
  "Conversations" title (§9). Whether a direct conversation has a row
  is decided by `design/2026-10-27-start-window.md` §3's rule for what
  Chats lists, with that rule's exception in start-window §6.1.
  Whether a channel has a row is decided by
  `design/2026-12-03-channel-join-leave.md`: §5.3 always lists a joined
  channel; for a channel not joined, §6.4 lists it only while it holds
  an unread or kept post; and for a channel that was left, §7.3 lists
  it only while it holds an unread or kept post. The conversation has no
  row, for example, when a channel that is left (in this process or an
  earlier one) or not joined holds nothing unread or kept any more,
  whether the person left it while it was open, or it was listed only
  because it held an unread or kept post and then the person read its
  last unread post or unkept its last kept post (channel join/leave
  §6.4, §7.3); when every message row of a direct conversation was
  dismissed (swipe spec §8) while the conversation was open, and the
  conversation holds no other row that keeps it listed under
  start-window §3 and §6.1, such as a card the person sent into it, a
  received card proposal (read or not), or a card set aside as
  damaged; or when a direct conversation that the person opened with
  "Open conversation" on a contact's route row
  (`design/2026-10-21-contact-cards.md` §6.3) held no item when the
  person opened it and still holds none when they come back. A joined
  channel always keeps its row, even when every message row in it was
  dismissed. §11 item 24 gives each case named here, with its check.
  Other ways of leaving keep their own targets: "Hide conversation" in
  the conversation's header (swipe spec §10), and an identity's Switch
  back (`design/2026-11-04-identities.md`). With the list and the
  conversation side by side, Back leaves the app and no conversation
  is closed (§8). Opening a notification of the identity in front
  closes nothing in that layout either. That identity's Chats is
  already on screen (identities §9), and the conversation stays shown
  beside it (start-window §6.1, channel join/leave F17). Focus stays
  on the control that had it, because the conversation and that
  control are still on screen. The Back to Chats rule therefore never
  applies with the list and the conversation side by side.
- **The list.** Each conversation is a Material list item, at least
  72 dp tall, with 16 dp side padding:
  - an **avatar**, 40 dp, at the start (§5.1);
  - the **name** in body large (today's "...x6gY6Eri / human"), on one
    line, bounded by the time column and cut with an ellipsis at the
    end of its direction (§7), and bold when the conversation has
    unread messages; its side follows what it
    shows (§7's RTL item, a Chats row's title);
  - the **last message** under it in body medium, one line, cut with an
    ellipsis (§5.2);
  - at the end, the **time** of the last message in body small and,
    under it, the **unread badge**: the count in `on-tertiary` on a
    `tertiary` pill, 20 dp tall. With no unread messages there is no
    badge. When the last message is the person's own and still
    pending and nothing is unread, a clock icon takes the badge's
    place; with unread messages the badge shows, never the clock.
  - **The time column** (the time, with the badge or the clock under it)
    takes the width of its own text, up to a third of the row's text
    area. The text area is the row's width minus its two 16 dp side
    paddings, the 40 dp avatar and the 16 dp gap after the avatar. When
    the time is wider than a third of the text area, it wraps at its
    spaces ("Fri 17 Oct 2025" over two or three lines), and the name and
    the last message have the rest of the text area. A time of day
    ("11:59 PM") and "Yesterday" never break, and a date breaks only at
    its spaces. Where a part of the time that never breaks (a time of
    day, "Yesterday", or one word of a date) is wider than the third,
    the column takes the width of that part: the time is never cut, and
    the name is cut instead. At 200 % on a 320 dp screen, for example,
    a time of day or "Yesterday" can be wider than the third. In a
    right-to-left locale, the column is at the left edge, with the same
    cap. In a row with no time (a joined channel with no post yet,
    §5.2), the column holds only the badge, when there is one. Why: a
    row whose name shows only as "…" cannot be told from its neighbours
    (WCAG 1.4.4, resize text). At 200 % on 320 dp, the row form of a
    date with a year (`DateRowOtherYear`) left the name as only "…". A
    cap of a third leaves the name at least two thirds of the text
    area wherever no part of the time that never breaks is wider than
    the third, and a date with a year still fits in the third, over two
    or three lines, as above. (Ruled
    2026-12-18 on rust-ui-dev-01's question, REPLY 01a28688. The case of
    a part of the time that never breaks and is wider than the third was
    settled in this revision.)
- **The selected conversation** (a wide screen shows the list and the
  conversation side by side) takes `primary-container` as its fill and
  a 4 dp bar in `primary` along its start edge, so it is not shown by
  colour alone: the fill measures only 1.7 (dark) and 1.1 (light)
  against the list pane.
- **Swipe to hide** follows swipe spec §10. Its fill follows the list
  item's full width.

### 5.1 The avatar

- A circle, its letters in label large. A peer you have not named shows
  two characters of the peer id, the last two before any "/" endpoint
  (the same characters the list already shows last in "...x6gY6Eri").
  A named contact shows what contact cards §6.1 gives, at each of the
  three sizes below: its accepted photo, else its name's initials (the
  first grapheme of the first and of the last word), on the pair its
  peer id picks, so a peer keeps its colour when it gains a name.
- **At large text the circle keeps its size, and the letters stop
  growing.** The circle is the size its place gives it (40 dp in the
  list, 36 dp in a conversation's bar, 96 dp on a contact's page),
  whatever the system font size. The letters follow label large up to
  40 % of the circle's diameter and never pass it: 14.4 dp on the
  36 dp circle, 16 dp on the 40 dp one, 38.4 dp on the 96 dp one. One
  limit per circle size, so every avatar of a size draws its letters at
  the same size. At 100 % label large (14 sp) is under every limit, so
  nothing changes there. The bar's letters stop growing just past
  100 %, and the list's at about 115 %. The letters' ink stays inside the
  circle at every font size, in both directions, for any two
  characters an avatar can show. That includes the widest: two
  full-width characters, the initials of a name in a script such as
  Chinese or Japanese (contact cards §6.1). At 40 % they stand 80 % of
  the diameter wide and 40 % tall, so the ink's corners are 0.45 of the
  diameter from the centre, inside the circle's 0.5. That is arithmetic
  on a glyph a full em wide, and the test in §11 item 26 checks it.
  Why: the avatar is decoration and the name beside it is the identity
  (below), and the name follows the font size. A circle that grew with
  its letters (about 56 dp at 300 %) would take its width from the
  name, at the font sizes where §8 already cuts that name with an
  ellipsis. This sets the avatar's letters apart from WCAG 1.4.4 (resize
  text), and only them: that criterion asks all text to follow the
  setting, and these characters are a repeat of the name's or the peer
  id's, which stay readable at full size in the name and in Details.
  Until 2026-12-22 this item gave the letters label large with no
  limit. On the software renderer, rust-ui-dev-02 measured that at
  200 % their ink passed the bar's 36 dp circle by 1 px right to left.
  At 300 % the ink was 53 px wide on that circle, and the title's "..."
  ran into it.
- Its colour is one of three pairs, picked from the peer id. The same
  id always gets the same pair, on every launch and both platforms:
  - teal: fill `#004d46`, text `#b8fff4` (dark); `#9ff2e5`, `#00201d` (light);
  - amber: fill `#5c3d00`, text `#ffdea8` (dark); `#ffdea8`, `#2a1800` (light);
  - navy: fill `#2e3a74`, text `#dde1ff` (dark); `#dde1ff`, `#141a3a` (light).

  The pick is the sum of the bytes of the peer id's canonical text
  form (UTF-8), modulo 3. Each pair holds at
  least 4.5:1 for its text.
- **It is never a trust signal.** Two peers can share an avatar. The
  avatar is decoration beside the name, which stays the identity
  (`human-client-ui.md` §3: labels and avatars are not authenticated by
  the transport). TalkBack reads the name and never the avatar.
- **A channel** has no peer id. Its avatar is a "#" on the navy pair,
  the same for every channel; its title already begins with "#" as text
  (`#name`), so direct and channel differ in text, never by colour alone
  (U2a, `app.slint`).

### 5.2 The last message

- The last message the conversation holds in this session, received or
  sent, as plain text: its first line that draws text, with the
  markdown marks removed (no bold, no link syntax; a link shows its
  text). The preview of a message the person sent starts with "You: "
  (§9).
- **A message that draws only markdown marks still has a preview.** A
  list item with no text draws only its marker, and that marker counts
  as the line's text: a message that is only "1." previews as "1.",
  and a message that is only "-" previews as "•", the marker its
  bubble draws. When no line of a message draws any text, its preview
  is its first non-blank source line, marks included, as the sender
  typed it; only the white space at the start and end of that line is
  removed. Examples are a message that is only ">", an empty quote
  drawn as a bar; a message that is only "---", drawn as a rule; and a
  message that is only "#", an empty heading, which the bubble does
  not draw at present. These three messages preview as ">", "---" and
  "#". A row therefore never shows an empty second line, or "You: "
  with nothing after it. The bubble's spoken text follows the rules of
  this bullet (§7). A marker beside text is removed
  from the preview and is not spoken: "> hello" and "1. milk" preview
  as "hello" and "milk".
- **Showing a preview never reads a message.** An unread message
  previewed in the list stays unread, keeps its durable copy and its
  badge count, until the person opens the conversation. On main
  761d72b3 a drag on a Chats row reads the conversation's messages
  unseen (found on the Pixel 9a, 2026-10-16, running swipe spec §11
  item 17). A preview must not add a second way to do that.
- A conversation is listed only while the app holds one of its
  messages, with one exception: a channel that the identity in front
  has joined is listed before its first post arrives (channel join and
  leave note §5.3). Such a channel's row shows no time, so its
  description uses a separate template (§9). That row's second line is
  what the row shows in the preview's place: `ChannelNoPostsYet`, or
  `ChannelNotJoinedNow` if the channel's stored join was refused when
  the identity's session opened (join and leave note §8). After a
  restart, any other conversation whose messages were all read and
  not kept is not listed at all.
- Every time on these screens is the local time the message reached
  this app (`local_at`), never the time a sender asserts
  (`sent_at_ms`), which a peer chooses. Day separators and the
  one-minute grouping use it too.
- The time is the last message's, computed in the phone's time zone:
  the time of day for today, "Yesterday", and for every earlier day a
  short date with its weekday, "Sat 17 Oct", with the year when it is
  not this year ("Fri 17 Oct 2025"); the row's accessible label reads
  the full date ("Saturday, 17 October 2026"). (The owner, 2026-10-21,
  at the phone: "not simply "Saturday" but "Saturday, 17 October
  2026"", and, asked where, the short form on the row and the full one
  in the day separator, "Today" and "Yesterday" kept. Until then this
  read the weekday alone within the last seven days.) A
  time later than now (a clock set back) counts as today, never as a
  future day. The time of day follows the phone's 12- or 24-hour
  setting (`DateFormat.is24HourFormat`), read again when it changes
  while the app is open: a person sets it once for the whole phone.
  The words (weekdays, months, the date and time templates) come from
  `labels.rs` in English; other locales' formats wait for the
  localisation contract to carry a second locale (ruled 2026-10-17 on
  rust-ui-dev's question: the app has no locale formatter, and one call
  into Android's per row was judged too costly for now).

## 6. A conversation

From the top:

- **Top app bar**, 64 dp:
  - a back arrow (48 dp target, labelled "Back to conversations"), which
    replaces today's outlined "Back to conversations" box;
  - the avatar, 36 dp, with its letters held as §5.1 says at large
    text;
  - an 8 dp gap between the avatar's circle and the name, at every font
    size, on the name's start side (its left, or its right in a
    right-to-left locale);
  - the name in title medium, alone and centred in the bar's height.
    No subtitle: the connectivity line is the device's and moves to
    Chats, and the path line is left out for now (Android review F7).
    When the device is offline, a notice banner says so (F7), under
    the app bar, or after the newest message when the notices leave no
    room for a message (below, "When the notices in a conversation");
  - an overflow menu (⋮, "More options") holding "Hide conversation"
    when the conversation is offered for hiding (swipe spec §10), and
    "Details". "Details" opens a dialog with the full peer id, or a
    channel's id, with "Copy PeerId" (or "Copy channel ID") and Close
    (Android review F11); the copy gives
    its exact canonical form (`human-client-ui.md` §11).
  The peer id is no longer shown on the conversation screen itself.
- **Messages as bubbles.**
  - Received: on the start side, `surface-container-high`, 18 dp
    corners with the corner nearest the sender 6 dp. Sent: on the end
    side, `primary-container`, the mirrored corner 6 dp.
  - A bubble is at most 80 % of the list's width. The text wraps inside
    it.
  - Under the text, inside the bubble, right-aligned: the status with
    its icon, then " · " and the time, in body small:
    every status label (`LabelKey`) has an icon:

    | status | icon |
    |---|---|
    | Unread | a dot in `unread-dot` |
    | Unread, kept (`UnreadAlsoKept`) | the dot, then the filled bookmark |
    | Read, not kept | none |
    | Kept | a filled bookmark |
    | Sending; Not confirmed, trying again (a message with either label is waiting: the words beside the clock are its waiting status, `waiting_text`, not the label) | a clock |
    | Not sent, send again or cancel; May have reached the peer, send again or cancel | an error icon, the icon and words in `error` |
    | Accepted by remote transport | a single check |
    | Accepted by local transport (a channel's send) | an outlined check |
    | Canceled; Canceled, may have reached the peer | a crossed circle |

    The words stay those of `human-client-ui.md` §5. A check never
    means read (§5 there).
  - Consecutive messages from the same side within a minute sit 2 dp
    apart. A change of side, 8 dp. A day change shows a centred
    separator in body small, naming the day: "Today", "Yesterday", and
    for every earlier day the full date with its weekday and year,
    "Saturday, 17 October 2026" (the owner's words, §5.2), with days
    counted as in §5.2. For a screen reader, the separator is an item of its own. It
    is read before the messages of its day.
  - In a **direct** conversation the author line ("...x6gY6Eri", "You")
    is removed: there are two parties and the bubble's side shows which.
    In a **channel**, received bubbles come from several peers, so each
    keeps its author as the bubble's first line, in title small
    (14 / 20, medium) in `primary`, with the author's full PeerId as its
    accessible description as today (U5a). Consecutive bubbles from the
    same author within a minute show it once. The author line stands at
    the left of the bubble's text area in both directions (§7's RTL
    item).
    TalkBack reads the author first in both kinds of conversation (§7).
- **What else a bubble holds**, each kept from today:
  - the **reply line** ("In reply to an earlier message", or its
    "not shown here" form, `human-client-ui.md` §15) at the top inside
    the bubble, in body small and `on-surface-variant`, after a 3 dp
    start bar in the bubble's text colour;
  - **links** as text in `primary` in a received bubble and in
    `on-primary-container` in a sent one, underlined, each a 48 dp
    target as today's link buttons are;
  - **code** lines on `surface` with `on-surface` text, in the code
    font; **quote** bars and **rules** in the bubble's text colour.
    Today's `Palette.pane` and `divider` become `surface-container` and
    `outline` wherever else they are used;
  - the **route** ("Route: {route}") is no longer drawn on each bubble.
    A direct conversation is keyed by its route, so every message in it
    has the same route; a channel message has none. Where the route is
    shown is `human-client-ui.md` §4's: on the conversation's Details
    while one conversation with the peer exists, and on every title for
    that peer once a second route exists.
- **The "Messages" heading** is no longer drawn: the bubbles show where
  the messages are. It stays as a heading for screen-reader navigation.
- **Row actions in the bubble's menu** (revised 2026-10-19 by
  `design/2026-10-19-android-review.md` F2; until then they were
  outlined chips under every bubble, visible at rest, which on the
  device took more room than the messages):
  - a Material menu anchored to the bubble, opened as the swipe spec's
    §7 says; each item 48 dp high, with a 24 dp icon in
    `on-surface-variant` before its label:

    | action | icon |
    |---|---|
    | Keep | bookmark add |
    | Dismiss | visibility off |
    | Stop keeping | bookmark remove |
    | Send again | refresh |
    | Cancel | close |
    | Show source | code |

  - Nothing shows under a bubble at rest. While its menu is open, the
    bubble keeps a pressed state layer (`on-surface` at 10 %) so the
    person sees which message the menu is about.
- **The swipe on a bubble.** The fill is drawn under the bubble's
  shape, across the list's full width, with the same colours, icon and
  label as today. Only its shape follows the bubble.
- **Composer.** A filled text field, 48 dp, fully rounded, on
  `surface-container-high`, with the placeholder "Message". Beside it a
  round 48 dp Send button: the send icon in `on-primary` on `primary`,
  labelled "Send". It is dimmed (38 % opacity) and inactive while the
  field is empty.
  - The field always takes focus and the keyboard on a tap, in every
    conversation the person can open, the untrusted peer's included:
    trust gates the send, never the composer (architect-cto-01,
    REPLY 01a159de-729d). Send always commits the message as a
    pending row first (`RETENTION.md` §2); a peer this profile does
    not trust is learned at the first attempt. The row then shows
    the needs-attention status, "Not sent, send again or cancel",
    with the reason `PeerNotTrusted` ("This peer is not trusted for
    this profile."), and its menu offers Send again and Cancel as
    swipe spec §7 gives them. Trust is changed only from Trust
    (`human-client-ui.md` §8); nothing in the conversation changes it.
  - The composer is absent in one state only: the app's network
    access is withheld (`network_denied`, `human-client-android.md`,
    "Runtime permissions and the network-denied state": "no send
    controls"). No field and no Send are drawn, and nothing takes
    their place at the bottom; the `NetworkDenied` notice with its
    action shows with the pane's other notices: under the app bar, or
    after the newest message when the notices leave no room for a
    message (below, "When the notices in a conversation").
    Wherever a focused field disappears this way, focus goes to that
    notice; on Android a revoke is expected to end the process
    (`human-client-android.md`, step 4, to verify on the device).
    Offline, by contrast, the composer stays: what is written waits
    (F7's banner). A composer is never drawn while it takes no input
    (Android review F16).
- **The storage notice** and the other notices keep
  `notice-background`, as a full-width banner with 12 dp corners under
  the app bar.
- **A notice with an action** takes one of two forms. The width of the
  space that the banner is drawn in decides which form. That width is
  read from the window alone, inside its safe area at the sides. On a
  narrow window, the space is the window. On a wide window, it is the
  pane that the banner stands in while the list stands beside it: the
  280 dp list pane for a notice on Chats (the no-reach notice), and,
  for a notice in a conversation, the window minus the 280 dp list and
  its 1 dp divider. While the list has stepped aside for the keyboard
  (android-review F9), the space is still worked out as if the 280 dp
  list and its divider stood beside the pane: the list stepping aside
  never changes the space, and so never changes the form. The words
  of the message, the words of the label and the text size never
  decide the form.
  - *Beside*, where that space is 600 dp wide or more: the message at
    the start edge and the action beside it at the end edge, with at
    least 8 dp between the message's box and the action. In a
    left-to-right layout the message is at the left and the action at
    the right; in a right-to-left layout, the message is at the right
    and the action at the left. This is the form that every notice
    with an action had before this bullet was written (2027-01-01).
    The action is never wider than half the banner's inner width.
  - *Stacked*, where that space is narrower than 600 dp: on every
    narrow window (Chats and a conversation alike), in a wide
    window's list pane at every width, and in a wide window's
    right-hand pane while the pane is narrower than 600 dp. Because
    the 280 dp list and its 1 dp divider stand beside the pane, the
    pane is narrower than 600 dp when the window, less its side
    safe-area insets, is narrower than 881 dp. The message takes the
    banner's whole inner width. The action stands under the message,
    its top 8 dp below the message's bottom, at the end edge: the
    right edge in a left-to-right layout,
    and the left edge in a right-to-left layout. The action keeps its
    48 dp target.
  - In both forms the action's label is drawn whole. The action has a
    maximum width: the banner's inner width in the Stacked form, and
    half of it in the Beside form. A label can be wider, on one line,
    than that maximum width. Only such a label makes the action
    narrower than the label's one-line width, and such a label is the
    only exception to the build's rule that an action is never
    narrower than its label (`tests/views.rs`
    `the_notice_action_keeps_its_labels_width_when_the_window_narrows`).
    The action then takes its maximum width, its label wraps at word
    boundaries, and the action grows taller than 48 dp to hold every
    line. A word longer than a line breaks at the line's end. A label
    is never cut and never ends in an ellipsis. In the Beside form the
    message keeps the rest of the inner width, minus the 8 dp gap: half
    the inner width minus 8 dp. The banner has a 12 dp margin on each
    side of its space, and its inner width is inside its 12 dp padding,
    so in a space 600 dp wide the inner width is 552 dp, and the
    message is never narrower than about 268 dp.
  - The reading and focus order is the message, then the action, in
    both forms and both directions (§7's RTL item).
  - When a resize, a split-screen change or a fold takes the width of
    the space from one side of 600 dp to the other, only the form
    changes. If the action held focus, the action keeps focus, and its
    ring stays as it was: drawn if it was drawn, not drawn if it was
    not. Neither the message nor the action is read
    out again. A rotation is a resize too: the app handles it in
    place, without remaking the window (the Activity's `configChanges`
    in `AndroidManifest.xml`). When Android does remake the window (a
    change of the app's language), no focus moves on its own, as
    `design/2026-10-19-android-identity.md` says of a recreation
    ("A recreation moves no focus of its own"). With a conversation
    open, a wide window narrowed to one pane keeps the conversation's
    banner, now as wide as the window, so the rules of this paragraph
    apply across that change too. The focus cases and their checks are
    in one table, in acceptance 28.
  - A notice without an action is its message alone, at the banner's
    whole inner width, in every space.
  - *Why.* rust-ui-dev-02 measured this on a host computer, with the
    desktop's renderer (QUESTION 01a2d174, 2027-01-01). At 14 px text,
    on a 360 × 560 window, the test label "Open Peers and add an
    address" made the action 211 px wide. Beside the action, the message
    was squeezed to 93 px wide and wrapped to 236 px tall. That left the
    message list 140 px tall, less than the 145 px height of one message
    of the conversation, so a focus ring on that message could not be
    drawn whole. The build's English labels at 2679f57ee are shorter,
    but a translated label can be as long as the test's. Material's
    banner guidance (checked against Material 2's Banners page;
    Material 3 has no banner page of its own) puts a banner's actions
    under its text on a phone when the text runs past one line, and at
    14 px on a phone most notices do. The window alone sets the width of
    the space, never the banner's content: a notice changes form only
    when the window changes, never because of its own text, and the rule
    has no layout loop. For the same reason, the list is counted as if
    it stood beside the pane while it has stepped aside. The list steps
    aside when the messages have too little height, the notice's height
    counts in that test, and the form sets the notice's height, so a
    space that changed with the list would loop (rust-ui-dev-02, REPLY
    01a2d28b, 2027-01-01). Counting the list while it has stepped aside
    has no effect that the person can see, because of two rules that
    this file sets for F9's steps while the keyboard is up. First, F9's
    *N* is the height of the pane's notice as it was last drawn with
    the list beside it, not its height at the width it would have once
    the list has stepped aside, and it is not 0 while the notice has
    stepped aside. Second, every notice in the right-hand pane steps
    aside on F9's step 2, not only the network notice: the session
    notices, the migration notice and the P-up notice alike. With *N*
    held that way, the list gives the messages width, not height, so
    they still have less than *M* once the list has stepped aside. So
    whenever the list steps aside, the notice steps aside too, and no
    notice in the right-hand pane is drawn while the list has stepped
    aside. Holding *N* also keeps F9's own test from looping: a notice
    that stepped aside does not come back when its absence makes room.
    rust-ui-dev-02's j385 build does both (`app.slint`
    `notice-height`, "last measured while shown", and `notice-aside`,
    which tests every pane notice with the same test as `list-aside`).
    When the keyboard closes, the list and the notice come back, and
    the notice comes back in the form that it had before. For a narrow
    space, two other options were rejected. Wrapping the label beside
    the message still squeezes the message. Capping the action at a
    share of the width squeezes the message too, and on a narrow space
    the cap wraps even short labels. In the Beside form the space is
    600 dp or more, so the half-width cap leaves the message at least
    about 268 dp, and it wraps only a label wider than about 276 dp on
    one line (review F4 of PR #988).
  - *When the notices on Chats leave no room for a row.* On Chats, the
    notices under the app bar are drawn in one of two ways. The room
    for a row decides which way. That room is the height of the Chats
    screen under its app bar, minus the height of every notice shown
    there. A notice's height is read at the banner's own width. The
    banner's width, and its 12 dp margin on each side, are the same in
    both ways, so a notice is as tall in the list as when it is fixed,
    and the choice has no layout loop. A banner drawn narrower inside
    the list would be taller there. Its height could then move the room
    back across the test below (one Chats row plus its ring's reach
    above and below), and the choice would loop. For that
    reason, the banner keeps its width even where the list has padding
    of its own (rust-ui-dev-02 measured the padding of the list's
    column as 5 px on each side, REPLY 01a2d309, 2027-01-01).
    The snackbar is not counted in the room: it stands over the
    bottom of the list for a few seconds and then is gone (§7), and
    counting it would change the way the notices are drawn while a
    person reads.
    "One Chats row", in the test below, is the tallest row that the
    text size and the locale can draw, whatever rows the list holds:
    the name and the last message on one line each, the time in its
    date form, wrapped at its spaces as the time column does (§5), and
    the unread badge under the time. The build measures that row with
    the longest date that the locale's date form draws, and records the
    date it used. Why the tallest row and not the shortest: a row taller
    than the shortest, with its time wrapped or its badge shown, must
    still be drawn whole with its ring when it has focus while the
    notices are fixed (§7's focus scroll). Why a row that the text size
    and the locale draw, and not a row that the list holds: the rows'
    times and badges change as messages arrive, and the way the notices
    are drawn would change with them while a person is reading, with no
    change of text size, window or notices.
    - When that room is at least the height of one Chats row plus the
      reach of the row's focus ring above and below it, the notices
      stay fixed under the app bar, as they were before 2027-01-01,
      and the list scrolls under them.
    - When the room is less, the notices become the first items of the
      Chats list and scroll with it. With the list at its top, the
      notices are drawn under the app bar, in the same order as when
      they are fixed, and the rows follow them. A notice that runs past
      the screen's bottom edge while the list is at its top shows the
      rest of its lines as the list scrolls down: every line of its
      message and every line of its action's label is drawn at some
      scroll position of the list, and the action is drawn whole, with
      its ring, when it holds focus. A notice taller than the height
      under the app bar is never drawn whole at once, but nothing in it
      is cut. Scrolling down takes the notices off the screen, and
      scrolling back to the top brings them back. No notice is removed,
      shortened or cut, and no row is made smaller.
    - A drag scrolls the list in both ways. A drag that starts on a
      notice, including one that starts on its action, scrolls the list
      once it moves past the platform's drag threshold, as a drag on a
      row does. When the notices are fixed, they stay where they are
      and the rows scroll under them; when they scroll with the list,
      they move with it. Once the drag has moved, it presses nothing:
      the action is not activated when the finger or the button is
      released. A tap on a fixed notice outside its action does
      nothing, and never opens the row that the notice covers. The
      wheel, the keys and Tab scroll the list as before, so a person
      who does not drag can still scroll it. Why: a person who drags
      over the top of the screen to scroll expects the list to move, as
      it does in any other list, and before this drag rule a drag on a
      fixed notice did nothing (rust-ui-dev-02, QUESTION 01a2d5ab,
      2027-01-02). On the Pixel 9a, a drag from the action is checked
      with the run of acceptance 28.
    - These two ways apply to Chats on a narrow window and to the
      280 dp list pane of a wide window. On a wide window the session
      notice stands in the right-hand pane, so the list pane carries
      the no-reach notice alone. A landscape phone's window is short.
      At 915 × 411 with 14 px text, the no-reach notice left 216 px for
      the list, so the notice stays fixed. With 28 px text, the notice
      was 282 px tall, ran 16 px past the window's bottom edge and left
      0 px for the list, so the notice scrolls with the list
      (rust-ui-dev-02, REPLY 01a2d309, desktop renderer).
    - The reading and focus order is the same in both ways: the app
      bar, each notice's message and then its action, then the rows.
      When focus moves to a row or to a notice's action that is out of
      view, that row or action is scrolled into view, with its ring
      drawn whole (§7's focus scroll).
    - When a change of text size, of the window's height, or of the
      notices shown takes the room from one side of the test above to
      the other (one Chats row plus its ring's reach above and below),
      only the way the notices are drawn changes. Focus stays where it
      was, its ring drawn or not as it was, and nothing is read out
      again, as for a change of form above, except when the change is
      a notice that shows and takes focus: then focus goes to that
      notice (the bullet below that begins "A notice that takes
      focus"), and its text is read out (for the locked notice, the
      unlock note's F11 and F12). After
      every change that takes the room across the test, a notice that
      shows and takes focus included, the control that holds focus
      stays in view, and when no control in the list or its notices has
      focus, the list shows its top. A notice that
      takes the place of one that clears in the same slot (the P-up
      notice returning when a session notice clears, unlock note §4)
      is one change of the notices shown, not one notice clearing and
      then another showing: the test above is applied to the room
      after the swap, the room with the slot empty is never tested,
      and the slot is never drawn empty between the two.
      The build's session slot is worked out in one render from one
      model state (`crates/human/ui-slint/src/lib.rs`: the render that
      reads `session_notice` also calls `render_unlock_notice`, on
      origin/main at d162d02fc), so the swap reaches the screen as one
      change when the model makes it in one update.
      The test is applied to the notices as they are laid out once the
      change is complete, never to a notice that is still being built:
      the toolkit builds a new notice over more than one pass, and in
      one swap the notices measured 497 px, then 273 px, then 531 px. The
      way the notices are drawn, the list's scroll and the focus scroll
      follow the last of these. A way taken from the middle figure sent
      the list to its top (rust-ui-dev-02, QUESTION 01a2d5ab,
      2027-01-02). The build chooses the way one turn of the event loop
      after the change. Whether a real window draws one frame in the
      way that the middle figure gives, or draws the slot empty, is not
      measured: a frame-by-frame recording of the swap, on the desktop
      and on the Pixel, is owed (acceptance 28).
    - The notices on Chats do not raise the window's minimum height,
      because they scroll with the list when the room is short. The
      window can be made shorter than the notices, and then they scroll
      with the list.
    - These two ways are Chats'. A conversation's notices have two ways
      of their own, tested against the room for one message, not one
      row: the bullet below that begins "When the notices in a
      conversation".
    - *Why.* On Chats at 200 % text on a 360 × 560 window, the no-reach
      notice with its Peers action (215 px tall with the build's words)
      above the `NetworkDenied` session notice with its action (282 px)
      left no room for the list, and a Chats row of one line for each
      text and no badge is 89 px tall, 99 px with its ring's reach
      (rust-ui-dev-02, REPLY 01a2d309,
      2027-01-01, desktop renderer, #989 after its first review round;
      REPLY 01a2d28f had measured 225 px and 292 px before that round).
      The session notice ran 29 px past the window's bottom edge, and
      its "Allow network access" action ended 17 px below that edge, so
      the person could neither see nor touch the action. Either notice
      alone left room for such a row: 253 px with the no-reach notice,
      186 px with the session notice (these figures are the host's Noto
      Sans).
      Neither notice can be removed. The no-reach notice is shown when
      its two facts are true, and for nothing else (add-a-peer §5.6),
      and the notice for network access withheld must always say why
      nothing can be sent (the composer bullet above). Neither can be
      shortened, because a label and a message are never cut. With both
      notices fixed, no row could be reached, and the two notices,
      497 px together, did not fit in the 468 px under the app bar.
      When the notices scroll with the list, no word and no row is
      lost, and the reading order stays the same. Only a person who
      needs the room sees the notices scroll, and everyone else sees the
      fixed notices. A hypothesis, not tested with a person: a person
      who scrolls the notices away knows that the notices are at the
      top of the list, because the list opened with them in view.
    - A notice that takes focus when it shows (the locked notice after
      a cancelled prompt, add-a-peer §5.1 and the unlock note's F12) is
      scrolled into view, whether or not the person had scrolled the
      notices away: with its action when the whole notice fits, and
      otherwise as the rest of this bullet says. §7's focus scroll does
      the same for any control that the app focuses.
      When a part of a notice takes focus while the notices scroll with
      the list, the whole notice is scrolled into view, with its ring's
      reach above and below, when it fits in the list's view that way.
      When it does not fit, the part that holds focus is scrolled into
      view with its ring drawn whole: the action when Tab reaches it,
      and the notice's message when the notice takes focus as it shows.
      The rest of the notice is then drawn at some scroll position of
      the list, as for any notice taller than the height under the app
      bar. Showing the action alone when the message holds focus would
      leave the text that is read out above the view (rust-ui-dev-02, QUESTION
      01a2d5ab, 2027-01-02).
    - *Deliberately left out.* When a notice that takes no focus shows
      while the person has scrolled the notices away, and showing it
      does not change the way the notices are drawn (they scrolled with
      the list before it showed and still do), the list does not scroll
      back to the top, because that would move what the person is
      reading: the rows in view stay where they were on the screen,
      including when the new notice takes the place of one that clears. The
      person sees the new notice when they scroll back to the top. When
      showing such a notice does change the way the notices are drawn,
      the bullet above that begins "When a change of text size" applies.
      A notice that takes focus when it shows follows the bullet above
      that begins "A notice that takes focus", whether or not showing it
      changes the way the notices are drawn.
  - *When the notices in a conversation leave no room for a message.*
    A conversation's pane shows at most one notice at a time, in one
    slot under the app bar: a session notice (`NetworkDenied` among
    them), else the offline banner, else the notice shown once, else,
    on a wide window only, the migration notice, else the P-up notice.
    On a narrow window, a conversation shows neither the migration
    notice nor the P-up notice (the build's render in
    `crates/human/ui-slint/src/lib.rs`, which `app.slint`'s
    `has-notice`, `pane-migrated` and `pane-unlock` follow). The
    notices of this bullet's heading are that slot's, and "the notice"
    below is the one notice that the slot shows. The
    notice is drawn in one of two ways, and the room for a message decides which
    way. This holds on both clients, on a narrow window and in a wide
    window's right-hand pane.
    - The room is the height of the conversation's pane under its app
      bar, less the composer's height when the composer is drawn, less
      the height of the notice shown there. The composer's height is
      counted with one line in its field, whatever the draft holds: the
      field grows as the draft gets longer, and on the desktop, where no
      keyboard rises, a growing draft would otherwise change the way
      the notice is drawn while the person types. As on Chats, a
      notice's height is read at the banner's own width, the banner
      keeps that width and its 12 dp margins in both ways, and so the
      choice has no layout loop. The snackbar is not counted, as on
      Chats.
    - "One message", in the test below, is the tallest message with
      one line of text that the text size, the locale and the kind of
      conversation can draw, whatever messages the conversation holds:
      the author line in a channel, the reply line, one line of text,
      and the status line with the time, for the status whose words
      take the most lines in a bubble 80 % of the list's width. The
      build measures that message with the locale's longest status
      words and records which status it used. Why the tallest, as on
      Chats: messages arrive and change their status while a person
      reads, and the way the notice is drawn must not change with
      them.
    - When the room is at least one message plus its ring's reach
      above and below, the notice stays fixed under the app bar, and
      the messages scroll under it. This is the only way that the build
      drew before 2027-01-02.
    - When the room is less, the notice becomes the last item of the
      conversation's list. It comes after the newest message and
      scrolls with the messages. The composer, when it is drawn, stays fixed
      at the bottom, under the list.
    - *Where the list opens.* A conversation opens at its end, and the
      list stays pinned there while its messages or its height change,
      until the person moves the list (the Android review's S3 and F9 step 5;
      the build's `pinned` in `app.slint`). When the notice scrolls
      with the messages, the list's end holds the notice: the
      conversation opens with the notice whole at the bottom of the
      list's view, and above it as much of the newest messages as
      fits. A message that arrives while the list is pinned is added
      above the notice, and the notice stays in view. When the notice
      is taller than the list's view, the list opens, and is pinned,
      with the notice's top at the top of the view instead, so that
      the notice's message is in view; the rest of the notice is drawn
      as the list scrolls down, and the messages as it scrolls up.
      When the messages and the notice together are shorter than the
      list's view (a conversation with no messages, or with a few
      short ones), the list does not scroll: its items stand from the
      view's top, as a short conversation's messages do in the build,
      and the notice stands right after the newest message, with the
      empty space under it. Every line of the notice's message and
      action is drawn at some scroll position of the list, and the
      action is drawn whole, with its ring, when it holds focus. No
      notice is removed, shortened or cut, and no message is made
      smaller.
    - The reading and focus order, when the notice scrolls with the
      messages, is the app bar, the messages, the notice's message and
      then its action, and then the composer when it is drawn. It is
      not the fixed way's order, in which the notice comes before the
      messages. In both ways the order is the order on the screen
      (WCAG 2.4.3, focus order, and 1.3.2, meaningful sequence): an
      order that went from the app bar to a notice drawn at the bottom,
      past every message, would not match what a person sees. With a
      hardware keyboard, the notice's action is then reached after every
      message, as the composer is in both ways, because the notice
      stands next to the composer. This bullet does not change where
      focus goes when a conversation opens.
    - When a change of text size, of the window's height, of the
      notice shown or of the composer moves the room across the test
      (one message plus its ring's reach above and below), the Chats
      bullet above that begins "When a change of text size" applies,
      with the conversation's list in place of the Chats list: focus
      and its ring, nothing read out again, the swap in one slot, and
      the layout once the change is complete. What the list shows after
      the change is this bullet's: a list that was pinned stays pinned,
      at its end, or at the notice's top when the notice is taller
      than its view; otherwise the control that holds focus stays in
      view; and when no control in the pane holds focus, the message
      at the top of the list's view stays where it was on the screen.
    - A notice that takes focus when it shows is scrolled into view as
      the Chats bullet above that begins "A notice that takes focus"
      says. One such notice is the `NetworkDenied` notice, when the
      composer that held focus disappears (the composer bullet above).
      A notice that takes no focus and shows while the list is not
      pinned moves nothing on the screen, as on Chats (*Deliberately
      left out* above). When such a notice shows while the list is
      pinned, the list stays pinned, and so the notice comes into view.
    - A drag that starts on the notice in the list, including one that
      starts on its action, scrolls the list as a drag on a message
      does, and once it has moved it presses nothing, as on Chats.
    - *While the keyboard is up* (Android), this test is not applied.
      The Android review's F9 steps are applied instead: the notice
      steps aside on F9's step 2 when F9 says so, with *N* the
      notice's height as last drawn, which is the same in both ways.
      A notice that F9 does not step aside keeps the way it had when
      the keyboard opened, and the list stays anchored so that the
      newest message's end is in view (F9 step 5); a notice in the
      list below that message is then drawn as the list scrolls down.
      When the keyboard closes, the notice comes back in the way that
      it had, and the test is then applied to the layout once it is
      complete. Why: the keyboard takes height from the pane, and F9
      and this test both read the notice's height; with both applied
      while the keyboard is up, one could step the notice aside and
      the other bring it back.
    - *Why.* With the `NetworkDenied` notice stacked at 200 % text on
      a 360 × 560 window, rust-ui-dev-02 measured 166 px of height left
      for the messages with the host's Noto Sans, where the newest
      message of one line needed 102 px, or 112 px with its ring's
      reach (rust-ui-dev-02, REPLY 01a2d683). With DejaVu Sans, the
      font that CI draws with and that many Linux desktops use by
      default, the notice was taller: 97 px were left, and the message
      needed 110 px with its ring's reach (desktop renderer, QUESTION
      01a2d5ab, 2027-01-02; REPLY 01a2d28b had measured 156 px left
      and 112 px needed with Noto Sans, before the notice's words were
      shortened in #989). The desktop ships no font of its own, so a
      person can see this conversation, and a longer translation or a
      landscape phone leaves less room. With the notice fixed, the
      newest message was cut at the view's bottom edge, and its focus
      ring could not be drawn whole (§7's focus scroll). The notice is
      put at the list's end, not at its start as on Chats, because a
      conversation opens at its end and Chats at its top: in both, the
      notices are in view when the screen opens. At the start of a
      conversation's list, the notice would be out of view whenever
      the conversation is long enough to scroll, and in
      `NetworkDenied` the person would see no composer and nothing
      saying why; that notice must always say why nothing can be sent
      (the composer bullet above). At the end, it stands where the
      composer would be, next to what it explains (the Gestalt
      principle of proximity), and next to the composer when the
      composer is drawn.
      Two other options were rejected. A notice area with a scroll of
      its own puts two scrolling areas on one short screen, draws a
      notice cut at the area's edge until the person scrolls it, and
      makes a drag move one area or the other, by where the drag
      starts. Keeping the notice fixed and drawing as much of the
      newest message as fits, as F9 accepts with the keyboard up,
      leaves the message's ring, status and time out of view, with no
      way to bring them in.
      A hypothesis, not tested with a person: a person who scrolls up
      to older messages knows that the notice is at the end, because
      the conversation opened with it in view. A person who scrolls up
      and then cannot say why nothing can be sent would show that this
      hypothesis is wrong.
    - *Deliberately left out.* Whether a conversation's notice counts
      in the desktop window's minimum height is left as the build has
      it. A drag that starts on a notice fixed under a conversation's
      app bar is left as the build has it: the Chats drag rule is not
      extended to it here.

## 7. Snackbar, focus, motion

- **The snackbar** becomes Material's: `inverse-surface`, 4 dp corners,
  at least 48 dp tall, 12 dp from the screen's sides, above the
  composer in a conversation and 12 dp above the bottom of the screen's
  safe area on the Chats list, and in a conversation without a
  composer (§6, network access withheld). The text is in `inverse-on-surface` and Undo is a text
  button in `inverse-primary`, with a 48 × 48 dp target. Its behaviour
  follows swipe spec §6.
- **Focus.** Every focusable control draws a 3 dp ring 2 dp outside its
  edge when it holds focus while the person uses the keyboard: a Tab
  or an arrow key shows the ring, and a touch or a pointer press hides
  it. The ring stays hidden until the next Tab or arrow key. A pointer
  that only moves over a control, without a press, hides no ring. On
  the desktop the ring hides as the press goes down. On Android, it
  hides as the finger goes down on most presses, and as the finger lifts
  on a press that the app is told about only when the press ends. In
  rust-ui-dev's j405 build, on main with #924 (`273fb87c0`; delivery
  message 01a27971), the presses that the app is told about only when
  they end are a press on a
  text field, on the identity switcher's title, on the long-message
  reader's scroll area, and on a disabled identity key or a disabled
  primary button, and a press on no control, such as one on empty
  surface (any other heading, note or line that is a focus stop counts
  as a control here, and its press hides the ring as the finger goes
  down); the build's delivery message lists each of them, and acceptance
  13 checks each of them on the phone with a finger held on it. On those
  presses the ring stays drawn while the finger is held, and during a
  drag that scrolls the reader, and is hidden once the finger lifts, so
  what the person sees after the press is the same as after a press
  whose ring hides as the finger goes down. A mouse or trackpad click on
  Android arrives as a touch and follows the same timing as a finger
  (read from the toolkit's source, not yet run). A touch that the system
  stops sending to the app before it ends, as it does with Android's
  Back gesture, ends for the app when the system stops sending it: the
  touch hides the ring like any other touch (§5), at the latest at that
  moment, wherever it started and whether or not the gesture then goes
  back. So in a check that any design note runs with a keyboard and
  whose result is read from the ring, "Android's Back" means the Back
  key or the navigation bar's Back button, never the gesture. The timing
  at the lift is a limit of Slint 1.18.1, carried by name: its Android
  backend gives the app no sign of a press before the toolkit routes it,
  and the only sign it gives that a touch began is a sign it also gives
  for a hover. The limit no longer applies once the toolkit gives the
  app either of two signs: a sign of a press before the toolkit routes
  the press, or a sign, at the moment a touch begins, that a hover does
  not also give. Either sign lets the ring hide as the finger goes
  down. Whether the toolkit will give either sign is tracked by
  rust-ui-dev's job j401. These
  rules for the ring hold on every screen, including the screens of
  `design/2026-10-19-android-identity.md` (§8 there). Hiding the ring
  does not move focus. A press, by touch or by pointer, moves focus
  onto the pressed control if that control takes focus on a press;
  otherwise the press itself does not move focus. A control takes
  focus on a press if it holds text that the person can edit or
  select, and only while it is enabled. Such a control is a text
  field, whether editable or read-only (the composer, a name field, a
  field that shows a PeerId). On Android, such a control takes focus
  when the finger lifts, as Android's own text fields do. No other control
  takes focus on a press: not a button, a menu item, a list row or a
  bubble, whether enabled or disabled, and not a heading, a note or a
  line of text that is a focus stop only so that the keyboard and the
  screen reader reach it. This rule is the same as Android's touch
  mode, in which a touch gives focus only to a view that is focusable
  in touch mode, as Android's text fields are. It matches what a
  person expects: a person who taps a field expects to type into it,
  and a person who taps a title expects nothing to change. Where a
  press opens, closes or changes something,
  the rule for what the press opens, closes or changes says where
  focus goes, as it does after any other input. A touch swipe does not
  move focus by itself (`design/2026-10-16-message-swipe.md` §7). The
  ring sits on the
  control's container, so its colour depends on that container: `primary` on the
  surfaces and bubbles, `focus-ring-on-inverse` on the snackbar,
  `focus-ring-on-notice` on a notice banner (§3, each 3:1 or more). Today the Chats list
  draws none and a conversation's buttons only thicken a grey border
  from 1 to 2 px, which is hard to see. The ring follows the control's
  shape: round for the back arrow and Send, rounded for bubbles, menu items
  and list items. Where any design note says that the app scrolls a
  control into view, or keeps it in view, "in view" includes the
  control's ring while the ring is drawn: the scroll leaves room for
  the ring (its 2 dp gap and its 3 dp stroke, 5 dp in all) between the
  control and the edge of the scrolling area that the control is
  scrolled to, so that when the scroll ends, that edge does not cut
  the ring. While no ring is drawn, "in view" means the control
  itself, with no room left for a ring.
  Why: a ring cut at the area's edge no longer shows which control
  holds focus (WCAG 2.2, 2.4.11 Focus Not Obscured), and a person who
  uses the keyboard has no other way to see which control holds focus.
- **TalkBack.** A bubble is read as one item: author ("You" for one's
  own), the text, the status, the time. A line that draws only its
  marker is read as that marker. A message that draws no text is read
  as the text of its preview (§5.2), without "You: ". A bubble that
  draws only "1.", or only the bar of an empty quote, is therefore
  never announced with no text. Its label is `UiText::Item` (§9), on
  every platform, so the desktop's screen readers read the same order.
  A day separator is an item
  of its own, read before the messages of its day (§6), so the day is
  heard there and not on every bubble. A bubble's default action opens
  its menu (swipe spec §7).
  Swipe spec §7's labels are unchanged. A conversation row in the list
  is read as one item too: its name (the row's label), then its
  description: the kind (direct or channel, in words), the unread count
  when there is one, the last message as the list shows it, then its
  time when the row shows one. The
  preview is what a sighted person reads first after the name, so a
  TalkBack user hears it in the same place (§9's templates). This needs a new
  description template in place of today's `ConversationDescription`
  ("{kind}, {unread}"); language-culture writes it. TalkBack is not
  reachable on Android today (Slint 1.18.1's Android backend has no
  accessibility bridge, rust-ui-dev's finding of 2026-10-16), so this
  reading order is the target once it is.
- **Motion.** This note owns two motions: Material's press ripple, and
  the scroll that brings a newly focused control into view. Every
  other motion belongs to the note that specifies it, with its own
  reduced-motion rule there (the swipe's in
  `design/2026-10-16-message-swipe.md` §7, the wait mark's in
  `design/2026-10-22-add-a-peer.md` §5.1 and §5.3, the reader's arrival
  in `design/2026-11-04-long-message.md` §9). "Remove animations" is the
  setting that the swipe note's Reduced motion bullet names (the
  system's animator duration scale at 0). Under it:
  - there is no ripple: the press shows as a flat state layer
    (`on-surface` at 10 %);
  - the focus scroll is instant. Whenever focus moves to a control that
    is out of view, by Tab, by a press or by the app, and whenever the
    soft keyboard opens over the focused control, the list or page
    jumps to show the control ("in view" as the Focus bullet above
    defines it, with its ring), and no position in between is drawn.

  With the setting off, the focus scroll may glide. A check that reads
  which control holds focus, or that takes a screenshot of a ring,
  after focus moves, takes its reading after the scroll has ended.

  Why: a person who turns animations off
  does so because movement on screen costs them, often for vestibular
  reasons. A scroll that follows a key press is motion from an
  interaction, which the person must be able to turn off (WCAG 2.2,
  2.3.3 Animation from Interactions). The jump loses nothing: the
  control and its ring are in the same place at the end.

  What the toolkit does today. Since Slint 1.19.1 (#968), the toolkit
  makes the focus scroll itself, smoothly, on every focus move and
  when the soft keyboard opens. On 1.18.1 the scroll jumped. Slint's
  Android backend makes the focus scroll instant when
  `ValueAnimator.areAnimatorsEnabled()` is false, which is what
  "Remove animations" sets. The backend reads that value when the app
  starts, and again each time the app's window becomes active, so a
  change made in Settings applies when the person comes back to the
  app. This account of the toolkit is ux-designer's reading of the
  code of i-slint-core 1.19.1 (`window.rs`, `items/flickable.rs`) and
  i-slint-backend-android-activity 1.19.1 (`javahelper.rs`), and
  rust-ui-dev-01 reads that code the same way. None of it is measured
  on a phone.

  On the Linux desktop the target is the same, under the desktop's own
  setting (for example, GNOME's `enable-animations` off). Today no
  such setting is read there. Slint's winit backend reads one only on
  Windows: in i-slint-backend-winit 1.19.1, the motion preference is
  set only from `windows_settings.rs`, on Windows (ux-designer's
  reading of that code, and rust-ui-dev-01's; not measured). The
  desktop shell also tells the views that motion is on
  (`crates/human/ui-slint/src/gesture.rs`, the desktop's settings). So
  on Linux no motion is reduced, neither the focus scroll nor any
  other. This gap is the limit that the plan already carries (desktop
  reduced motion, unproved), not a requirement met. Which setting the
  shell reads is for architect-cto and rust-ui-dev to settle.
  Acceptance 18.
- **RTL.** Everything mirrors: received bubbles on the right, sent on
  the left, avatars on the right in the list, the back arrow pointing
  right. The snackbar mirrors too: text at the start, Undo at the end
  (on main 761d72b3 it did not, swipe spec §11 item 16's run of
  2026-10-16).
  What mirrors is where a control stands, never the order it is
  reached in, on every screen and dialog of the app: Tab, Shift+Tab
  and a screen reader go in the logical order, the one the same screen
  has left to right (identities §11 gave the rule for its own screens;
  this is the one statement for all of them). A page's app bar stands
  the back arrow at the start edge (the right), the title beside it,
  and every action, the overflow ⋮ included, at the end edge (the
  left), never beside the back arrow: a contact's page, an identity's
  page and a conversation alike. A dialog's buttons stand at its end
  edge in mirrored places and keep their Tab order. Acceptance 25.
  The window's panes mirror as well. Wherever two panes are shown, the
  list stands at the start edge (the right), the divider beside it,
  and the second pane at the end edge (the left), whatever it holds: a
  conversation, a card page, or the empty-pane placeholder. Inside each
  pane every place mirrors as above. Tab still goes from the list's pane
  to the second pane, as it does left to right. A card page (a
  contact's page, an identity's page, the add-identity form) mirrors
  its body, not only its bar: the avatar, Add a photo, Save, Open
  conversation and every other control in the body stand at the start
  edge, and so do its labels and captions. Where a design note says
  "left", "right", "left-hand" or "right-hand" and does not say which
  direction it means, the word describes the left-to-right layout.
  Right to left, that place is mirrored, unless the note says that the
  place stays. Acceptance 27.
  Text keeps its own direction, unless a rule below sets it. Android
  does this by default: the first strong character sets a paragraph's
  direction, and the paragraph's alignment follows that direction
  (`android:textDirection` and `android:textAlignment` at their
  defaults). Material's
  bidirectionality guidance says the same: numbers and untranslated
  text are not mirrored. So each kind of text has its own rule:
  - The app's own words stand at the start edge, aligned by the
    window's direction and not by their first character (Android's
    `viewStart`). This one is a choice, not Android's default. With
    it, a string not yet translated still lines up with the translated
    words beside it. A right-to-left check made with English words
    also shows the whole mirror.
  - A machine string runs left to right and stands at the left,
    whatever the window's direction, isolated from the text around
    it. A machine
    string is any identifier or code the app shows: a PeerId, a key
    fingerprint, a ChannelId, an address, a conversation's id line.
    Where it wraps, every line starts at the left, so its groups are
    read and compared in the same order on every screen (identity note
    §5). Its label is the app's own words and stands at the start edge.
    Right to left, the label and its value therefore stand at opposite
    sides, as they do in other Android apps, and the value keeps its
    place on the line under the label.
  - Text a person typed or received (a name, a message, a draft) takes
    the direction of its first strong character, whatever the window's
    direction: Latin text runs left to right and stands at the left;
    Arabic or Hebrew text runs right to left and stands at the right.
    Text with no strong character (only digits, punctuation or emoji)
    runs left to right and stands at the start edge, in a field and in
    a bubble alike: in a right-to-left window, "1." stays "1." and
    stands at the right. The field and the bubble show such text in
    the same order, so a message does not change when it is sent.
    Running such text left to right differs from Android's default,
    which runs such text in the window's direction. The difference is
    a limit of the UI toolkit, not a preference: Slint 1.19.1 runs a
    paragraph with no strong character left to right whatever the
    window's direction, and only a direction mark in the text would
    change that paragraph's direction (rust-ui-dev-02's reading of its
    source, REPLY 01a2a6f5-80e7). A mark could be added to a text the
    app only shows, such as a bubble, but a mark in a field would be
    written into the person's draft or name. With a mark in the bubble
    only, the composer would show "1." and the sent bubble ".1". No
    mark is added to a field's text or to a message's text. The rules
    of this bullet hold wherever the text is: in a text field (the
    composer included; a field for a machine string has its own rule,
    below), a bubble, a row's
    preview, a card's name. A field's direction follows its text as
    the text changes. An empty field's caret and placeholder stand at
    the start edge.
  - Text of several paragraphs (a message or a draft with line breaks)
    stands at one side as a whole: the side of the first paragraph that
    has a strong character. Each paragraph still runs in its own
    direction, so the words of each paragraph stay in their own order:
    only the side is shared, not the order. For example, when a
    message's first paragraph is Hebrew and its second is Latin, both
    paragraphs stand at the right. A first paragraph with no strong
    character, such as a paragraph of digits alone, does not decide the
    side: when a message's first paragraph is digits alone and its
    second is Latin, both paragraphs stand at the left, in a
    right-to-left window too. Where no paragraph has a strong
    character, the text stands at the start edge. A paragraph with no
    strong character runs left to right (the bullet above, on text a
    person typed or received), both inside a text of several
    paragraphs and on its own. Acceptance 27's view tests check the
    side of such a paragraph, and its phone run checks the order of
    its characters. This shared side differs from Android's default,
    which aligns each paragraph by its own direction. The difference
    is a limit of the UI toolkit, not a preference: Slint 1.19.1 gives
    one text element one alignment for all its paragraphs
    (rust-ui-dev-02's reading of its source, REPLY
    01a2a659-4aaf). Drawing each paragraph as its own element would give
    each its own side, but a screen reader would then read one message
    as several items, and selecting or copying across paragraphs would
    no longer work. This rule holds on the phone and on the desktop
    alike. Once the toolkit can align each paragraph by its own
    direction, this rule is replaced by Android's default: each
    paragraph stands at the side of its own direction.
  - A field for a machine string (an address, a pasted PeerId) runs
    left to right from its first character: its text and caret stand at
    the left. Its caret stands at the left while the field is empty
    too, so the caret does not move when the first character is typed.
    Such a field has no placeholder: no design note defines one for it,
    and §9's string table lists only the composer's placeholder. An
    earlier revision of this bullet gave the field a placeholder; the
    app never had one (rust-ui-dev-02's QUESTION 01a2a78d).
  - A Chats row's title and a channel bubble's author line follow what
    they show, not the window's direction. What a title shows is of
    three kinds:
    - A short PeerId ("...x6gY6Eri"), a short PeerId and a route
      (`DirectTitle`, "...x6gY6Eri / {route}") and a channel's title
      ("#" and its ChannelId) are machine strings. They follow the
      machine-string bullet above: left to right, at the left of the
      title's or the author line's text area, in both directions.
    - A contact's name alone is text a person typed or received. It
      follows the bullet above on text a person typed or received, as a
      row's preview does: a Latin name stands
      at the left and a Hebrew name at the right, in both directions,
      and a name with no strong character stands at the start edge.
    - A title that is a contact's name with a mark beside it stands at
      the side of the name's first strong character, and its parts run
      in the name's direction. The mark holds a short PeerId, a route or
      both. Such titles are `ContactTitle` ("{name} ({peer})"),
      `ContactTitleTwinBoth` ("{name} ({peer}, {route})") and any other
      form contact cards §6.1 gives, among them `DirectTitle` with the
      name in place of the short PeerId ("{name} / {route}"). A Latin
      name has its mark at its right and the whole title at the left.
      A Hebrew name has its mark at its left and the whole title at the
      right. Where the name has no strong
      character, the title stands at the start edge and runs left to
      right. The short PeerId and the route inside the mark run left to
      right, isolated as every machine string is. The side is decided
      by the name's first strong character, not by the title's: the
      name is isolated in the title as drawn (contact cards §3), so,
      whether or not the mark is isolated too, the drawn title's first
      strong character is never the name's. The title takes its side
      from the name only, so a contact's row does not change sides
      when a mark appears (another contact takes the same name, or the
      contact gains a second route) or disappears. A row's preview of one's own message
      stands at the start edge because it holds the app's words
      ("You: "). The title templates above hold only punctuation around
      the name and the mark, and no words, so that reason does not
      apply to them.
    A channel bubble's author line shows the author's short PeerId (a
    machine string): it stands at the left of the bubble's text area,
    in both directions, and the bubble itself stays on the start side
    (§6). The line is shown on received bubbles only, so "You" is
    never an author line. If a later note gives the author line a
    contact's name, the name rules here apply to it. What a channel's
    author line shows is architect-cto's to decide, not this note's.
    The long-message note's acceptance A12 lists the author line among
    the places that show a contact's name. No author line shows one, so
    that case of A12 has nothing to check until a note gives the
    author line a contact's name.
    Where a Chats row's title is cut (§8), the ellipsis stands at the
    end of its direction: at the right of a title that runs left to right, at
    the left of one that runs right to left. Only the side and the order
    of the text inside the title's area follow what it shows. The row
    itself mirrors as above: the avatar at the start edge, the time at
    the end. These rules on a row's title hold on the Chats list only.
    The same title
    in the conversation's app bar stands beside the back arrow, as
    above. A title named inside a sentence of the app's words (the
    share offer's, for one) follows that sentence. A notification's
    title is drawn by the system. Before this bullet, the title and the
    author line stood at the start edge whatever they showed; #967
    built them so (rust-ui-dev-02's QUESTION 01a2a78d).
  A received name stays inside its bidirectional isolate wherever it is
  shown (contact cards §3). Which digits a locale draws is
  language-culture's, not this note's. Acceptance 27 checks these
  text rules too.

## 8. Edge cases

- **System font size 200 %.** The list item grows in height. In the
  list item, only the name and the last message are cut, each on one
  line with an ellipsis. The time is never cut: it wraps inside its
  column, or, where a part of the time that never breaks is wider than
  a third of the text area, the column widens to fit that part (§5,
  the time column).
  An earlier revision said that only the last message was cut in the
  list item. That was never true: the name was also cut, beside "11:59"
  (rust-ui-dev-01's screenshots, 2026-12-18). A menu item's label wraps
  rather than being cut. An app bar's title takes one line, cut with an
  ellipsis, with one exception: Chats' title, "Conversations", is never
  cut. It wraps at a word boundary, and a word wider than its line
  breaks inside the word. Chats' title is never cut with one identity
  held, and with two or more. For the bar that shows the switch, the
  identities note states the rule and its reasons
  (design/2026-11-04-identities.md §12, "The Chats bar when the switch
  does not fit beside the title"). With one identity there is no switch:
  the bar has one row of controls, and the title wraps beside the ⋮. The
  reason is the same with one identity: an ellipsis hides part of the
  heading from the person who enlarged the text to read it (WCAG 1.4.4).
  Until 2026-12-18, this item said that every app bar's title was cut,
  Chats' included. From 2026-11-23, that was not true with two or more
  identities. With one identity, the build on main cut the title until
  rust-ui-dev-02's #941 (13cacca0d) merged on 2026-12-20. Chats'
  connectivity subtitle takes one line, and its short texts fit on that
  line without an ellipsis (Android review F7). Every control keeps its
  48 dp target. An avatar keeps its circle's size, and its letters stay
  inside the circle (§5.1).
- **A very long message.** The bubble wraps. It never widens the list.
- **A message with no text** (only a part this client cannot show). The
  bubble shows the existing placeholder text, in `on-surface-variant`.
- **Two peers with the same two characters.** They share the letters,
  and possibly the colour. The names tell them apart (§5.1).
- **Light scheme on an OLED phone in the dark.** Nothing to do. The
  app follows the system's setting and never picks its own scheme.
- **A conversation selected and then hidden** on a wide screen. The
  selection goes with it, as today.
- **Back with the list and a conversation side by side.** Back leaves
  the app, as it does from Chats: the list is already on screen, so
  there is no screen of the app to return to. This is the platform's
  default for a list and its detail shown together (Material 3's
  adaptive list-detail layout, which goes back only when the panes
  shown would change). The selection and any draft are kept, and the
  conversation is open again when the person comes back, in either
  orientation.
- **A display cutout in landscape.** The cutout's inset sits at one
  side. The surface next to it reaches under it: the list pane's when
  the list shows, the conversation's when the list has stepped aside
  for the keyboard. Content, touch targets and the selected row's bar
  stay inside the safe area. No strip of the window's own background
  shows there (S2 of the Android review: edge-to-edge).
- **A message's status line longer than the bubble.** A pending
  message's status ("May have reached the peer, send again or cancel")
  can be wider than the bubble. The line wraps inside the bubble; the
  time stays whole, on the line's last row, and never runs past the
  bubble's edge, at 100 % and 200 %.

## 9. Words

New and changed text a person reads. language-culture finalised the
English (2026-10-16). rust-ui-dev names the keys and commits the values
to `labels.rs`; the names below are suggestions, apart from the keys
that exist.

| key | text | where |
|---|---|---|
| `Conversations` (exists) | Conversations | the list's app bar title, in place of today's heading: the same key and the same text |
| `Composer` (exists) | Message | the composer's placeholder. The placeholder is the text field's label, so it is the same key. A second key with the same text would fail the `labels.rs` test that every `UiText` is distinct |
| `OwnLastMessage` | You: {message} | the list's subtitle when the last message is one's own. `{message}` is the preview text. A template, not a prefix: `labels.rs` fills a template by placeholder and never joins strings, so a translation can reorder it |
| `Details` | Details | the conversation's overflow menu |
| `MoreOptions` | More options | the conversation's overflow button's label, Android's own words for it. Chats' overflow has `AppOptions` |
| `AppOptions` (new) | App options | the Chats app bar's overflow button's label (Android review F12). It must say the menu is the app's, not a conversation's, since both buttons show side by side on a wide screen. A proposal; the words are language-culture's |
| `NetworkDenied` (exists) | Network access is off for this app. You can read your messages, but you cannot send or receive messages until you allow network access. | the notice under the app bar while network access is withheld and no composer is drawn (§6), and where focus goes if a focused field disappears |
| `PeerNotTrusted` (exists, `ErrorClass`) | This peer is not trusted for this profile. | the reason on a pending row whose send was refused for trust (§6, Composer) |
| `TrustHeading` (exists) | Trust | the Chats overflow menu's entry that opens Trust (Android review F12); the shield's label `TrustSettings` has no use left on Chats |
| `StateShortDirect`, `StateShortRelayed`, `StateShortPartial`, `StateShortOffline`, `StateShortUnknown` (#313, on main) | Online, direct · Online, relayed · Online, limited · Offline · Status not known | Chats' connectivity subtitle, one per `human-client-ui.md` §7 state; the full state text is the subtitle's accessible description (Android review F7) |
| `OfflineBanner` (#313, on main) | language-culture's | the notice banner under a conversation's app bar while the device is offline (F7) |
| `DetailsPeerId`, `DetailsChannelId`, `DetailsRoute`, `CopyPeerId`, `CopyChannelId`, `Close`, `PeerIdCopied`, `ChannelIdCopied` (#313, on main) | PeerId · Channel ID · Route named by the peer, not verified: "{route}" · Copy PeerId · Copy channel ID · Close · PeerId copied · Channel ID copied | the Details dialog and its copy confirmation (Android review F11); they replace `ConversationId`'s "Identifier, select to copy" |
| `Today`, `Yesterday` | Today, Yesterday | day separators; `Yesterday` also in list times (for today the list shows the time of day) |
| weekdays (seven keys, `Monday` to `Sunday`) | Monday, Tuesday, Wednesday, Thursday, Friday, Saturday, Sunday | inside `DateFull` only |
| short weekdays (seven keys, `MondayShort` to `SundayShort`) | Mon, Tue, Wed, Thu, Fri, Sat, Sun | inside the row templates only; the owner's "Sat 17 Oct", 2026-10-21; key names are rust-ui-dev's: one pattern for weekdays and months (today weekdays are full with a `Short` suffix for the short form, `Saturday`/`SaturdayShort`, and months short with a `Full` suffix for the full one, `October`/`OctoberFull`; one suffix for both) is a suggestion |
| full months (twelve keys, `JanuaryFull` to `DecemberFull`) | January, February, March, April, May, June, July, August, September, October, November, December | inside `DateFull` only |
| months (twelve keys, `January` to `December`) | Jan, Feb, Mar, Apr, May, Jun, Jul, Aug, Sep, Oct, Nov, Dec | inside the row templates only (`DateRowThisYear`, `DateRowOtherYear`); `DateFull` takes the full months |
| `DateRowThisYear` | {weekday} {day} {month} | a list time before yesterday, this year: "Sat 17 Oct"; also the date that the long-message reader's `ReaderSent` line shows on screen for such a day (design/2026-11-04-long-message.md §5.1, §8); replaces `DateThisYear` and the weekday alone |
| `DateRowOtherYear` | {weekday} {day} {month} {year} | the same, another year: "Fri 17 Oct 2025", in the list and in the `ReaderSent` line on screen; replaces `DateOtherYear` |
| `DateFull` | {weekday}, {day} {month} {year} | a day separator before yesterday, a row's accessible label for its date, the day that `ReaderSent`'s accessible label reads for a day before yesterday (its `{day}`, design/2026-11-04-long-message.md §5.1, §8), and every `{date}` in the contact-cards note's strings (design/2026-10-21-contact-cards.md §10), including today's date and yesterday's. Example: "Saturday, 17 October 2026", the owner's words |
| `Time24` | {hour}:{minute} | the time of day, phone set to 24-hour: "01:18", "13:05" |
| `TimeAm` | {hour}:{minute} AM | the time of day, phone set to 12-hour, before noon: "1:18 AM", "12:05 AM" just after midnight |
| `TimePm` | {hour}:{minute} PM | the same, from noon: "1:05 PM", "12:30 PM" |
| `ConversationDescription` (exists, new value) | {kind}, {unread}, {preview}, {time} | a list row's description as TalkBack reads it (§7), with unread messages. `{kind}` is `DirectConversation` or `ChannelConversation` as today, `{unread}` is `UnreadCount` ("{count} unread"), `{preview}` the subtitle as shown (with "You: " for one's own), `{time}` the list's time as spoken: the time of day for today, "Yesterday", and `DateFull` for any earlier day ("Saturday, 17 October 2026"), never the short row form (§5.2) |
| `ConversationDescriptionRead` | {kind}, {preview}, {time} | the same, with nothing unread; `{time}` as in `ConversationDescription` |
| `ConversationDescriptionNoTime` (new) | {kind}, {preview} | the same, for a row that shows no time: a channel listed before its first post arrives (§5.2). `{kind}` is `ChannelConversation`, and `{preview}` is the row's second line as shown: `ChannelNoPostsYet`, or `ChannelNotJoinedNow` for a channel whose stored join was refused. The two descriptions read "Channel, No posts yet" and "Channel, Not joined now". Such a row holds no message, so it has nothing unread, and this template alone covers it. Each of the three templates is filled whole: an empty `{time}` or `{unread}` is never left in a template that names it, so the description never ends with a comma. The English is final (language-culture, 2026-12-14) |
| `Item` (exists, new value) | {author}: {body}. {status}, {time} | a message bubble's label, as TalkBack reads it (§7), on every platform: "You: See you at six. Kept, 01:18". `{time}` is the time of day that the bubble shows, whatever day the message is from. The day is read once, from the separator before that day's messages, not on every bubble |

The weekday, month, date and time values are final (language-culture,
2026-10-17; the dates the owner asked for on 2026-10-21, final on that day). What the code fills in, and what a translation may change:
- `{day}`, `{year}`, `{hour}` and `{minute}` are numbers in ASCII
  digits. `{day}` has no leading zero. `{minute}` always has two
  digits. In `Time24`, `{hour}` has two digits (00–23). In `TimeAm`
  and `TimePm` it has no leading zero (1–12): 12 is the hour from
  midnight to 1 AM, and from noon to 1 PM.
- In the row templates, `{weekday}` and `{month}` are the short
  values (three letters, no period), because the list's time column is
  narrow. The owner asked for "Sat 17 Oct" on 2026-10-21. Until then,
  this note kept the weekday whole, because a short weekday is harder
  to read. For that reason, the row's accessible label reads the full
  date. The day separator has room, so `DateFull` takes the full
  weekday and the full month.
  Every `{date}` of the contact-cards note's strings is `DateFull`
  too; that note's §10 lists those strings, and this note does not
  repeat the list. Each of them is a line with room, and TalkBack reads
  it as it is shown (ruled 2026-12-17 for `ContactNameFromCard` and
  `DetailsCardShared`, and 2026-12-18 for the contact page's other
  provenance lines). That `{date}` never says
  Today or Yesterday: in `DetailsCardShared`, "on Today" would not be
  correct English, and one form keeps a date reading the same way in
  every line.
- A time of day ("1:05 PM"), `Today` and `Yesterday` are each laid out
  as one unit and never broken across lines, wherever a line that holds
  one wraps, for example in the list's time column (§5), a bubble's
  status line (§8), the long-message reader's `ReaderSent`, and a card
  proposal's `CardReceivedAt` line (design/2026-10-21-contact-cards.md
  §5.4). A date may break between its words, in `DateFull` and in the
  row dates. The templates in the table, and `labels.rs`, keep ordinary
  spaces: the code holds the unit together, not the translation
  (language-culture-en's answer, 2026-12-18), so no translator has to
  know the rule or type a character they cannot see. For a script that
  puts spaces between words, the code turns each U+0020 inside the
  filled time of day, `Today` or `Yesterday` into a no-break space
  (U+00A0). It does this to the filled value alone, before that value
  goes into the template that holds it. It never does this to the whole
  string, because a date in that string may break. Any other space a
  translation gives (U+202F, or a U+00A0 that the translator typed)
  stays as it is. In a script where a line can break between two
  characters with no space between them (Chinese, Japanese, Thai), a
  no-break space does not hold the unit together. The code then needs
  another way, which has not been chosen or measured yet (no such locale
  is shipped today). (On main at 72ba0f428, rust-ui-dev-01's #933
  makes the spaces in the filled value no-break in the code in four
  places, each with a test: the list's time column
  (`a_time_piece_wider_than_the_cap_keeps_its_width_on_one_line`), a
  bubble's status line (`a_bubbles_time_of_day_is_drawn_unbroken`),
  `ReaderSent` (`the_sent_lines_time_is_drawn_unbroken`) and
  `CardReceivedAt` (`a_cards_received_time_is_drawn_unbroken`).)
- Each date and time is one whole template, never assembled: a
  translation may reorder the parts ("Sep 30"), and may put its AM or
  PM word before the time. That is why AM and PM are two templates,
  not one template with an `{am_pm}` word.
- A numeric date ("9/30") is not used: it reads differently in
  different countries.

A row's description is two templates, not one with optional parts,
because `labels.rs` never joins strings: each case is a whole sentence
a translation can reorder. The commas give TalkBack its pauses. The
row's accessible label stays its name (`row.title`, as today), so the
description does not repeat it. The description keeps `{kind}`: the
subtitle no longer says "Direct conversation" or "Channel", and a "#"
read aloud is not a kind (U2a, §7). The two values are final: with
the name first, TalkBack reads a row as, for example, "…x6gY6Eri /
human, Direct conversation, 2 unread, You: See you at six, 01:18".

A bubble's label, `Item`, puts `{body}` between the author and the
rest, in §7's reading order. `{body}` can be long, hold several lines
and end with any punctuation, so the template marks both of its ends:
a colon after the author, as in the list's "You: {message}", and a
full stop after the body, so a screen reader pauses before the status
even when the body ends with no punctuation. A body that ends in "?"
or "!" then shows "?." to a braille reader; that costs less than a
status run into the last word. The status and the time are short and
are separated by a comma, as in the list's descriptions.

The title stays "Conversations", not "Chats". The app calls each item
a conversation ("Hide conversation", "Conversation hidden", "Back to
conversations"), and one noun for one thing is easier to read than
two. "Chats" in this file and the swipe spec names the screen, not a
word the person sees.

The swipe spec's focus table (§11 item 21, added by InterWeave #286,
on main) names the `Conversations` heading as a focus target.
With this change the "Conversations" title is that target.

## 10. Deliberately left out

- **Search** and a **New chat** button. The mockup showed them for
  placement only. Neither exists, and adding them is a product decision.
- **Dynamic colour** (Material You, colours from the wallpaper).
  InterWeave keeps its own colours, so the app is recognisable.
- **Contact names and photos, and new channel features.** Separate
  work. Channels that exist today keep what they show (§5.1, §6).
- **The desktop client.** It shares `Palette`, so it changes colour with
  this. Its layout is not specified here.
- **Haptics and sounds.** No change.

## 11. Acceptance

On the Pixel 9a, dark and light scheme, at 100 % and 200 % font size:

1. Every pair in §3's contrast table meets its need, measured from a
   screenshot, in both schemes. The avatar pairs (§5.1) hold 4.5:1.
2. Chats: the app bar's title is "Conversations", with the device's
   connectivity under it (an icon, none when the state is unknown,
   and a short text, read whole at 200 % on 320 dp). With a keyboard:
   ⋮ opens its menu with focus on the first item, Escape returns focus
   to ⋮, "Trust" opens Trust with focus on its title, and Back from
   Trust returns focus to ⋮. Its overflow button is labelled `AppOptions` and
   its menu holds "Trust", which opens Trust; no shield shows. The
   bottom outlined button is gone.
3. Chats: each row shows the avatar, the name, the last message, the
   time and, with unread messages, the badge with
   their count. The name is bold exactly when the badge shows. With
   nothing unread and one's own pending last message, the clock shows
   in the badge's place.
4. An unnamed peer's avatar shows the last two characters of the peer
   id before any "/", in the pair the byte sum modulo 3 picks (checked
   by a ui-model test over fixed ids). A named contact's avatar, in the
   list and in the conversation's bar, shows its photo or initials as
   §5.1 says, on the same pair as before it was named; naming a peer,
   or deleting the contact, changes the letters and never the pair (a
   ui-model test). The same id has the same avatar after a restart and
   on desktop. A channel's avatar is "#".
5. **A preview reads nothing**: a conversation with 2 unread messages
   shows its last one in the list. After a restart without opening it,
   it still has both messages unread.
6. The preview is the first line that draws text, with markdown
   removed, a link showing its text. One's own reads "You: …". The
   time reads as §5.2 says for
   a message from today, yesterday ("Yesterday"), this week and earlier
   this year ("Sat 17 Oct") and a past year ("Fri 17 Oct 2025"), the
   row's accessible label reading the full date, and comes from
   `local_at` (a ui-model test with a
   peer-asserted time far off). With the phone set to 12-hour the time
   of day shows AM or PM, and switching the setting while the app is
   open changes the list's times. Messages that are only "1.", "-", ">"
   and "---" preview as "1.", "•", ">" and "---", and for each of
   these messages the `{body}` of its `Item` label is the same text as
   its preview, without "You: ". "> hello" previews as "hello", and
   the `{body}` of its `Item` label is "hello". Check: the preview by
   the ui-model test `a_body_of_marks_alone_previews_as_it_was_typed`
   (`crates/human/ui-model/src/body.rs`), and the preview with the
   label's `{body}` by the view test
   `a_marks_only_bubble_is_read_as_its_preview`
   (`crates/human/ui-slint/tests/views.rs`).
7. A conversation's app bar has the back arrow, avatar and name, and no
   subtitle. Offline, a notice banner under it says so; online or
   unknown, none shows. The overflow button is labelled "More options"
   and holds Details, and Hide conversation exactly when it is
   offered. Details is a dialog with the peer id, "Copy PeerId" and
   Close, and the copy gives the exact canonical id.
8. Received messages are on the start side and sent on the end side,
   with §6's fills, corners and width (at most 80 %). In an RTL locale
   the sides swap. Same-side messages within a minute sit 2 dp apart,
   and a day change shows its separator as §6 says: "Today",
   "Yesterday", and any earlier day as "Saturday, 17 October 2026".
9. In a channel, each received bubble shows its author, and the
   author's description is the full PeerId. In a direct conversation
   no bubble shows an author line.
10. Each status in §6's table shows its icon and its words. Accepted
    shows a check and never the words "Read" or "Seen".
11. A reply shows its reply line in the bubble, a link opens as today's
    link button does, and code, quote and rule lines keep their look in
    both bubble colours. No bubble shows a route line.
12. Every menu item, link, and the Send and back buttons measure at least
    48 × 48 dp to touch. Send is dimmed and does nothing while the field
    is empty.
13. Every focusable control shows the 3 dp ring under Tab: on the Chats
    list, in a conversation, on the snackbar's Undo and on a notice
    banner's buttons, in the colour §7 gives its container, and the
    ring measures 3:1 or more against it.
    A press moves focus only onto a text field (§7). This is checked
    on the phone with a hardware keyboard and a finger, and on the
    desktop with the keyboard and a mouse. In a conversation, Tab to a
    bubble, then press the header title: no ring shows, and one Tab
    draws the ring on the control after the bubble in Tab order, not
    on the control after the title. Tab to a bubble, then press the
    composer's field: no ring shows, and typed letters go into the
    field. The check with the header title ends with a press, so its
    result is read as message-swipe §11 item 21 reads a case that ends
    with a touch: by the one Tab that item names. The result of the
    check with the composer is read from the typed letters. A press on
    a disabled button leaves focus where it was. The ui-slint view
    tests check that a press on a disabled button leaves focus where
    it was (message-swipe §11 item 21), with a disabled text button
    pressed after a Tab to another control.
    The timing of §7's limit is checked on the phone with a hardware
    keyboard. Tab to a bubble, then hold a finger on the composer's
    field: the ring stays drawn while the finger is held (§7's limit), no ring
    shows once the finger lifts, and typed letters go into the field.
    Tab to a bubble, then hold a finger on the conversation's header
    title: no ring shows while the finger is held. After a Tab each
    time, hold a finger on the identity switcher's title, on a disabled
    identity key, on a disabled primary button and on empty surface. In
    the long-message reader, press Tab until the ring is on the
    reader's Back control, which does not scroll, then drag the
    reader's text. In each of these five checks, the ring stays drawn
    while the finger is held or drags, and no ring shows once the
    finger lifts. In a conversation, Tab to a bubble,
    then make Android's Back gesture from a point over the bubbles: the
    Chats list shows the conversation's row with no ring drawn (§5), and
    one Tab draws the ring on the row after that conversation's row. Tab
    to a bubble, then make an abandoned Back gesture. Every check in this
    item that makes a Back gesture is made with the phone set to gesture
    navigation (in Android's Settings, System, Navigation mode): the
    check above whose Back gesture goes back to the Chats list, and each
    check with an abandoned Back gesture. If the phone has no gesture
    navigation, each of these checks is blocked, not met, and the run's
    record says so. Make an abandoned Back gesture this way, here and in
    every check below that names it:
    put a finger down at the left or right edge of the screen, slide it
    inward until Android's Back indicator shows (the arrow that the
    system draws beside the finger, not the conversation's back arrow),
    then slide the finger, without lifting it, to the edge where it
    started, and lift it there. A try counts only when all three of
    these are true: the indicator showed; the screen that the try
    started on still shows after the finger lifts; and Android's events
    log shows that the system took the touch as a Back gesture (the
    reading below). If the indicator did not show, or the log does not
    show that the system took the touch as a Back gesture, the system
    may not have taken the touch as a gesture; a touch that the system
    does not take as a gesture reaches the app as an ordinary touch. If
    another screen shows after the finger lifts, the gesture went back.
    In each of these cases, the try is not counted, and the check is
    made again from the Tab that starts the check. If five tries at a
    check with an abandoned Back gesture are made and none of them
    counts, that check is blocked, not met, and the run's record says
    so. Three things here are read from Android's
    gesture navigation, not from this tree. Each is a hypothesis until a
    run shows it: that sliding the finger back to the edge before
    lifting it keeps Android from going back (each try shows this by
    the screen that it ends on); that the indicator shows only once the
    system has taken the touch as a gesture (a try in which the
    indicator showed but the log does not show that the system took the
    touch proves this false, and the run's record gives that try's log
    lines); and that a Back gesture can start anywhere in a strip
    along each side edge of the screen (the system's gesture inset,
    message-swipe §4), not only on the edge's last pixel.
    The reading that the system took the touch as a Back gesture is
    made from the computer the phone is connected to by adb. Just
    before each try, and before each control reading, read the phone's
    clock with `adb shell "date '+%m-%d %H:%M:%S.000'"`; after that try
    or reading, list the events log from the time that was read
    before it with
    `adb shell "logcat -d -b events -v time -T '<the time read>'"`,
    so that each listing holds only the lines of its own try or
    reading. The command writes `.000` as fixed text, not the clock's
    milliseconds, so the clock is read to the whole second only. Each
    reading of the clock is therefore made at least one second after
    the previous listing was made; otherwise a listing can begin with
    the previous try's lines.
    The system took a try's touch as a Back gesture when that try's
    listing has two
    `input_cancel` lines with the reason
    `input channel stole pointer stream`: one naming the window the
    check is made in, and one naming `[Gesture Monitor] swipe-up`.
    A line names a window when the window's name in it contains
    InterWeave's
    `org.interweave.human/org.interweave.human.MainActivity`, or, in
    the Settings check below, contains `com.android.settings/`. The
    name is matched as contained, not as the start of the line's
    name, because Android puts a hexadecimal id and a space before
    it (`1e49c10 org.interweave.human/...`, read on the Pixel 9a on
    2026-12-30). When the line naming that window comes with a line
    naming `[Gesture Monitor] edge-swipe` instead of the
    line naming `[Gesture Monitor] swipe-up`, the system took the touch
    as Android's gesture to go home, not as Back, and the try is not
    counted. Before the run's first check with a Back gesture, two
    control readings, each made on the Chats list, show that the log
    can be read this way with the phone and the build of the run: a
    Back gesture that leaves the Chats list gives both lines, and a tap
    with one finger at the side edge of the screen, without sliding,
    gives no `input_cancel` line naming InterWeave's window. If either
    control reading does not give the result named for it, every check
    in this item that makes a Back gesture is blocked, not met, and the
    run's record gives the log lines of both control readings. This
    reading was tried on the Pixel 9a on 2026-12-28 (Android 17, user
    build CP4A.261205.008.B2, gesture navigation, InterWeave 0.5.0),
    with touches injected by `adb shell input motionevent`, not made by
    a finger: a Back gesture that went back and an abandoned Back
    gesture each gave both lines, and the abandoned one gave them while
    the touch was still down; a tap at the edge gave no line; and
    Android's gesture to go home gave InterWeave's line with the line
    naming `[Gesture Monitor] edge-swipe`. Every try of that run
    started at the right edge; on 2026-12-30 the two control readings
    were made from the left edge, with injected touches, and gave the
    same results
    (`apps/human-android/device-runs/2026-12-30-pixel-9a-left-edge-controls.md`).
    In the 2026-12-28 run,
    InterWeave's line was logged between 13 and 20 screen pixels of
    travel from the edge, and the indicator was not drawn at 20 or 30
    pixels of travel and was drawn at 45, so in that run the system
    took the touch before the indicator showed. No try with a finger
    has been read this way yet, and the run's control readings are what
    show that the reading holds for a finger. The phone's Perfetto has
    no input-event trace on this build, so the log, not a trace, is the
    reading. The record of the 2026-12-28 run,
    `apps/human-android/device-runs/2026-12-28-pixel-9a-back-gesture-steal.md`,
    gives each try's touches and, for each try, which windows its
    `input_cancel` lines named. It gives those windows as a summary;
    it does not hold the logged lines themselves. The record shows
    that each
    gesture cancels the monitor of the other gesture, and that the line
    names the monitor that is cancelled: a Back gesture gives the line
    naming `[Gesture Monitor] swipe-up`, and the gesture to go home
    gives the line naming `[Gesture Monitor] edge-swipe`. The system,
    not InterWeave, gives the monitors these names.
    After a try that counts, no ring shows. In two checks, an ordinary
    touch would also leave no ring: the first check with an abandoned
    Back gesture (Tab to a bubble, then the gesture), and the composer
    check, which comes next. A try counts in these two checks, as in
    every check, only when the log shows that the system took the touch
    as a Back gesture, so a try that counts and leaves no ring meets
    the check. If a ring shows after a try that counts, the check fails.
    The check whose Back gesture goes back to the Chats list is met when
    a run shows its results above (the Chats list with no ring drawn,
    and the ring on the next row after one Tab). Tab to a bubble, then
    make an abandoned Back gesture with the
    finger put down on the composer's field, as near the left or right
    edge of the screen as the field reaches: no ring shows once the
    gesture is over. If the indicator does not show in five tries from
    the field, no part of the field lies in the strip along the side
    edge, and this check is blocked by the five-try rule above. The
    hypothesis behind §5's rule for the Back gesture is checked in one
    of the phone's own apps (Settings): move focus with Tab until a
    focus highlight shows, make an abandoned Back gesture, check that
    the same Settings page still shows, and see whether the highlight is
    gone. A try in which the page closed is not counted: a closed page
    shows no highlight, whether or not Android hides it. A try in which
    the indicator did not show, or whose log does not show that the
    system took the touch as a Back gesture, is not counted either: an
    ordinary touch also hides the highlight. If the highlight stays on
    the same page after a try that counts, §5's rule for the gesture is
    revised. A highlight that is gone after a try that counts confirms
    §5's hypothesis. With a
    mouse, on the desktop and on the phone where a mouse is available,
    move the pointer over controls after a Tab without pressing: the
    ring stays drawn. These checks are owed by a device run and are not
    met until that run.
14. The selected conversation on a wide screen shows its start bar as
    well as its fill.
15. The snackbar is Material's (§7), sits above the composer, or 12 dp
    above the bottom of the safe area on the Chats list and in a
    conversation with network access withheld, and in an RTL locale has its text at the
    start and Undo at the end.
16. At 200 % font size nothing overlaps, and nothing is cut except
    the one-line texts that §8 names as cut. On a 320 dp screen at
    200 %, a Chats row whose time is a date with a year shows that date whole over
    more than one line, in a column no wider than a third of the text
    area (§5), with at least the first letter of the name before its
    ellipsis. A row whose time is "Yesterday", and a row whose time is
    "11:59 PM" in the 12-hour setting, each show that time whole on one
    line, with the name beside it. The same holds in a right-to-left
    locale. A desktop window 320 px wide with the font at 200 % checks
    the layout. The run on the phone, with Android's renderer and
    fonts, is owed, and this item is not met until that run is made.
    On main at 72ba0f428 (rust-ui-dev-01's #933), one view test of the
    one-third cap tries a date with a year
    (`a_long_row_time_wraps_and_leaves_the_name_room`), and a second
    (`a_time_piece_wider_than_the_cap_keeps_its_width_on_one_line`)
    tries "Yesterday" and a 12-hour time, each wider than the cap, left
    to right and right to left, on the desktop's fonts. Neither view
    test is the phone run.
    With one identity held, at 200 % on a 360 dp phone and on the
    desktop's 280 px list pane, every letter of "Conversations" is
    shown, on one line or wrapped (inside the word when the word is
    wider than its line), never cut with an ellipsis, and the ⋮ keeps
    its 48 dp target beside it (§8). With two or more identities, the identities
    note's acceptance 26 is the check. With one identity held, on main
    at f3d587174 (Slint 1.19.1, rust-ui-dev-01's #968), two view tests
    in `crates/human/ui-slint/tests/identities.rs` check the
    one-identity case in the 280 px list pane and at 360 px, left to
    right and right to left, on the desktop's renderer and fonts.
    `with_one_identity_at_200_percent_text_the_title_shows_whole` runs
    at exactly 200 %: the title is on one line where its word fits the
    line, on two where it does not, never one line cut with an
    ellipsis, and the ⋮ keeps its 48 dp target and does not overlap the
    title. At 200 %, 1.19.1's text measure fits the word on the line at
    360 px, the phone's width, so this test does not reach the break at
    that width.
    `with_one_identity_at_twice_the_text_the_title_wraps_never_cut`
    reaches the break at both widths, with the title at 32 px, about
    229 % (200 % is 28 px): the word is wider than its line,
    the title breaks onto two lines, the ⋮ keeps its 48 dp target in
    the same row, and the connectivity subtitle stays under the title
    inside the bar. On 1.18.1 (main at 13cacca0d,
    rust-ui-dev-02's #941), that second test ran at 200 % and reached
    the break there. Before #941, the bar with no switch kept the title
    on one line and cut it. The view tests are not the phone run, and
    the one-identity check is not met until the run on the phone is
    made.
17. Every swipe spec §11 item still passes. Only the swipe's look has
    changed; the neutral fill holds §3's contrasts.
18. Under "Remove animations" no ripple plays, and the focus scroll is
    instant (§7, Motion).
    The check, on the Pixel 9a with a hardware keyboard: open a
    conversation of at least twenty messages, scrolled to its newest
    message. Record the screen with `adb shell screenrecord`, and press
    Shift+Tab from the composer until focus reaches a bubble above the
    rows that were in view. With the setting on, no frame shows the
    list at a position between where it started and where it ends. The
    frames meant are those from the key press that moves focus
    out of those rows to the first frame in which the focused
    bubble and its whole ring are in view. With the setting off, the
    same run shows frames at such a position in between. The run with the setting off is the
    control: it shows that the recording catches a glide. In a further
    run, the person turns the setting on in Settings while the app is
    in the background, then comes back to the app: the focus scroll is
    instant at the first focus move. The same holds for the soft
    keyboard, with the hardware keyboard disconnected (Android shows
    no soft keyboard while one is connected, unless "Use on-screen
    keyboard" is on): with the setting on, a tap on a text field that
    the keyboard opens over (one low on a page that scrolls, named in
    the run's record) shows the field above the keyboard with no frame
    in between; with the setting off, the same tap shows frames in
    between, as this step's control.
    On the phone: not yet run.
    On the desktop: blocked (not failed) until the shell reads a
    reduced-motion setting (§7, Motion).
19. TalkBack reads a bubble as author, text, status, time; a day
    separator as its own item, before the messages of its day; and a
    conversation row as name, kind, unread count, last message, time,
    the name once, and never the avatar: a person's
    check, as swipe spec §11 item 12, blocked until TalkBack reaches the
    app. The text of a row's description is checked now, without
    TalkBack, by a view test of the rendered row (as
    `crates/human/ui-slint/tests/views.rs` checks the unread and read
    templates), in two cases. (a) The row of a channel listed before
    its first post arrives is described by
    `ConversationDescriptionNoTime` with its placeholders filled: the
    kind, then the row's second line, and nothing after that line.
    This is checked on two rows: a joined channel, whose second line is
    `ChannelNoPostsYet`, and a channel whose stored join was refused when
    the session opened (join and leave note §8), whose second line is
    `ChannelNotJoinedNow`. (b) A row whose last message is from any day
    before yesterday reads its time as `DateFull`, not as the row's
    short date (§9).
20. With the list and a conversation side by side, Back leaves the app.
    Back in the app afterwards shows the same conversation selected,
    with its draft.
21. In landscape, nothing but the adjacent pane's surface shows in the
    cutout's inset, with the keyboard up and down.
22. A pending message in a phone-wide portrait window shows its whole
    time inside the bubble, at 100 % and 200 %.
23. **The composer** (§6), in every conversation on the phone, the one
    with a peer Trust does not list included: a tap on the field opens
    the keyboard and shows the cursor (`dumpsys input_method`
    `mInputShown=true`). Sending there to an untrusted peer leaves a
    pending row whose status reads "Not sent, send again or cancel"
    with the not-trusted reason. With the app's network access
    withheld, no composer and no Send are drawn, nothing is drawn in
    their place, and the `NetworkDenied` notice with its action shows
    under the app bar, or after the newest message when it leaves no
    room for a message (§6, "When the notices in a conversation").
24. **Back to Chats** (§5), in a narrow window: a phone-wide portrait
    window on the Pixel 9a, and a desktop window narrower than the
    two-pane width. The two rows of the table below that begin "the
    list and the conversation side by side" are not about a narrow
    window: they are about a window wide enough for both panes. Chats
    lists at least three conversations, so that the row of the
    conversation the person leaves is neither the first nor the last.
    "Keyboard" on the phone means a hardware keyboard, and the check
    there is the ring, seen in a screenshot, on the item that the
    "Focus goes to" column names: the Android build has no
    accessibility tree (§7), so no tool reads focus there. A keyboard
    run reaches the control it starts from with Tab, so focus is
    keyboard focus and the item in the "Focus goes to" column draws
    its ring (§5), whether the run then uses Android's Back (the key or
    the navigation bar's button) or opens the notification; the Back
    gesture is a touch, and is the case of the row that begins "a touch
    on the back arrow while no ring is drawn". "Tests" means a ui-slint
    view test that asserts the focused item after the person leaves
    the conversation or opens the notification, as the case says. When
    this item was written, on main 2f318a135, no code placed focus
    after Back in a narrow window (rust-ui-dev-01, REPLY 01a26e31),
    except when the snackbar's Undo had focus. In that case, focus went
    to the conversation's row
    (`leaving_with_focus_on_the_undo_focuses_the_conversations_row`,
    `crates/human/ui-slint/tests/swipe.rs`), and the fallback that the
    table below gives, from that conversation's row to the
    "Conversations" title, was not built. #909 (merged as
    72116a0d8) added `crates/human/ui-slint/tests/back_to_chats.rs`.
    On main c0b4fc3c3 that file holds view tests of rows of the table.
    Among them, two check the case of the table's row that begins
    "the snackbar's Undo had focus", one with the conversation's row
    standing and one with the row gone:
    `back_from_the_undo_with_the_row_standing_goes_to_the_row` and
    `back_from_the_undo_with_the_row_gone_goes_to_the_heading`. So on
    main c0b4fc3c3 the fallback to the "Conversations" title is built.
    Not every row of the table has a view test in that file.
    The phone check of the case that begins "a touch on the back arrow
    while no ring is drawn" was made on 2026-12-31 on the client code
    of main fb5f31583, with touches and key events injected by adb,
    not by a finger or a hardware keyboard
    (`apps/human-android/device-runs/2026-12-31-pixel-9a-back-to-chats.md`).
    No screenshot showed a ring after a tap on the back arrow (no ring
    drawn before the tap), or after the Back gesture (with or without a
    ring drawn before it). In each step, a Tab then drew the ring on the
    row after the conversation's row. In one of the record's three tries
    that began with a tap (its step 3), the first Tab drew nothing and a
    second Tab was needed; the record's section "The first Tab after
    step 3" describes it. The cases checked with a keyboard on the phone
    are still to be run.

    | Case | Focus goes to | Check |
    |---|---|---|
    | the back arrow pressed with Enter, focus on it | that conversation's row, its ring drawn | keyboard, on the phone and the desktop; tests |
    | Android's Back key or the navigation bar's Back button, focus on a bubble, the composer, the header title or ⋮ (one run each) | that conversation's row | keyboard; tests |
    | a touch on the back arrow while no ring is drawn, or Android's Back gesture whether a ring is drawn or not | that conversation's row, no ring drawn (§5, §7, Android review F5) | tests; on the phone, a screenshot shows no ring |
    | a press on the back arrow by a finger, a mouse or a trackpad, while another control shows its ring: the snackbar's Undo of a Keep, reached by Tab, so that the conversation stays listed | that conversation's row, no ring drawn (§5) | tests; on the desktop, Tab to the Undo, then a click on the back arrow: no ring in a screenshot, and then one Tab draws the ring on the row after that conversation's row; on the phone, the same with a hardware keyboard and a tap |
    | a screen reader's activate on the back arrow, with the same setup | that conversation's row, its ring drawn (§5) | tests, by the arrow's accessible action while the Undo shows its ring; no person's check: on the desktop, Orca moves keyboard focus to the arrow before it activates the arrow, so an Orca activate is the case of the first row (the back arrow pressed with Enter), and an Orca flat-review click is a pointer press, the case of the row before this one; on the phone, TalkBack is blocked until the build has an accessibility tree (§7) |
    | Tab to a bubble, then a touch elsewhere in the conversation that does not move focus (a touch swipe Keep on another row), then Android's Back key, the navigation bar's Back button or a notification opened | that conversation's row, no ring drawn (§5, §7) | tests; on the phone, a screenshot shows no ring, and then one Tab draws the ring on the row after that conversation's row |
    | a message arrives in another conversation while this conversation is open, and moves this conversation's row down the list | the row at its new place, scrolled into view | keyboard; tests |
    | a channel left while open (its Leave done, channel join/leave F7), holding nothing unread or kept, then Back | the "Conversations" title | keyboard; tests |
    | a channel left earlier in this process, or a channel not joined, listed only because it held an unread or kept post, opened, then either its last unread post read (by the opening or by loading earlier rows, start-window §5) or its last kept post unkept, then Back (four runs: each channel is tested twice, once by reading and once by unkeeping; the channel not joined is read by the opening; the channel left earlier in this process was left while it held more unread posts than its window loads (start-window §4), and is read by loading earlier rows up to its last unread post; in each reading run the channel holds unread posts and nothing kept, and in each unkeeping run the channel holds one kept post and nothing unread) | the "Conversations" title | keyboard; tests |
    | every message row of a direct conversation dismissed, the conversation holding no card, then Back | the "Conversations" title | keyboard; tests |
    | every message row of a direct conversation dismissed, the conversation still holding a card the person sent into it, then Back | that conversation's row | keyboard; tests |
    | every message row of a direct conversation dismissed, the conversation still holding a received card proposal, neither accepted nor declined, then Back | that conversation's row | keyboard, with the proposal shown in the conversation, and so read; no view test yet. The model test, run once with the proposal read and once with it unread, is `a_conversation_holding_a_received_proposal_stays_listed_after_every_message_is_hidden` (`crates/human/ui-model/tests/swipe.rs`), which checks that the conversation stays listed, not where focus goes |
    | a direct conversation whose only row is a received card that a page sets aside as damaged (start-window §6.1; planted as start-window §10 item 13b(e) plants it), opened, then Back | that conversation's row | tests: a view test over a conversation that Chats lists and whose page shows no item, because app-core, not the view, sets the damaged card aside, and app-core's recorded test (`crates/human/app-core/tests/window.rs`, `a_damaged_route_key_sets_its_proposal_aside_not_the_page`) checks that app-core sets it aside; keyboard, on the phone, blocked (not failed) until a way to plant such a card on Android is recorded (start-window §10 item 13b); on the desktop, such a card is planted as 13b says, and no recorded case checks this row's focus yet |
    | every message row of a joined channel dismissed, then Back | that channel's row | keyboard; tests |
    | a direct conversation opened with no item by "Open conversation" on a contact's route row, nothing sent, then Back | the "Conversations" title | keyboard; tests |
    | on Android, a notification of the identity in front opened while the conversation is open, focus on a bubble | that conversation's row, else the "Conversations" title | keyboard, on the phone, raising the notification as channel join/leave F17's check does; the desktop has no system notification (identities §9) |
    | the snackbar's Undo had focus | that conversation's row, else the "Conversations" title, as swipe spec §11 item 21 says for leaving the conversation | the check given there |
    | a channel's "Leave failed" Try again had focus | that conversation's row, else the "Conversations" title, as `design/2026-12-03-channel-join-leave.md` F16 says | the check given there |
    | Escape on the desktop | that conversation's row | blocked (not failed) until Escape closes a conversation in a narrow window (channel join/leave F16) |
    | the list and the conversation side by side, Back | cannot occur: Back leaves the app (§8, item 20) | — |
    | the list and the conversation side by side, on Android, a notification of the identity in front opened, focus on a bubble | the conversation stays shown and focus stays on the bubble (§5) | tests; keyboard, on a phone window wide enough for both panes, raising the notification as channel join/leave F17's check does |
    | TalkBack | the same targets as above | a person's check, blocked until TalkBack reaches the app (item 19) |

25. **Right to left, places mirror and order does not** (§7's RTL
    item). On each of Chats, a conversation (its app bar, and the
    long-message reader's bar), a contact's page, an identity's page,
    Your identities, Peers, Trust and its confirmation, and a channel's
    join page: Tab from the first stop, then Shift+Tab back, reaches the
    same controls in the same order right to left as left to right; a
    bar's back arrow, where it has one, stands at the start edge
    (right), and each bar's overflow ⋮ at the end edge (left), not
    beside the back arrow; a dialog's buttons stand at its end edge. Check: ui-slint view tests
    with the layout set right to left, at a phone width and a two-pane
    width, assert the order (the `bar_tab_order_*` tests) and each
    control's edge; on the Pixel 9a in an RTL locale, the same walk with
    a hardware keyboard, the ring seen in a screenshot at each stop.
    TalkBack's order is blocked, not failed, until the app has an
    accessibility tree (§7).
26. **An avatar at large text** (§5.1, §6). At 100 %, 200 % and 300 %
    font size, left to right and right to left, the list's 40 dp
    avatar, the conversation bar's 36 dp avatar and the contact page's
    96 dp avatar each keep their circle's size. Their letters' ink lies
    inside the circle. In the bar, the gap between the circle and the
    name's box is 8 dp. Check: ui-slint view tests on the desktop's
    renderer, at each of those sizes and in both directions. Each is
    run with a pair of the widest Latin letters ("WW") and with "#".
    All three avatars show a named contact's initials (§5.1, contact
    cards §6.1), so each of the three is also checked with two
    full-width characters; until 2026-12-31 only the contact page's
    was, while the list and the bar showed the peer id alone. The
    full-width case is ignored by
    default: a default run, CI's included, reports it as ignored and
    never counts it as passed. The case is run with `--ignored` on a
    host whose fonts draw the two characters. On a host whose fonts do
    not draw them, that run fails: the case was asked for and could
    not be checked. A mutation that removes the
    40 % limit makes the 200 % bar case fail. A view test is not the
    phone run. The run on the Pixel 9a, with Android's fonts, is owed,
    and this item is not met until it is made. On origin/main at
    c463f348e the letters had no limit (§5.1), and the bar's 8 dp gap
    was in the build but not in this file.
27. **Right to left, the panes, a card page's body and the direction
    of text** (§7's RTL item). With the layout set right to left:
    - **Panes.** In a window wide enough for two panes, the list's pane
      stands at the right, inside the window's safe-area inset, with
      the divider at its left and the second pane filling the rest at
      the left. This holds with each of these in the second pane: a
      conversation, a contact's page, an identity's page, the
      add-identity form and the empty-pane placeholder. Tab from the
      last stop in the list's pane reaches the first stop in the
      second pane, as it does left to right.
    - **A card page's body.** On a contact's page, an identity's page
      and the add-identity form, in a phone-wide window and in the
      second pane: the avatar, Add a photo, Save, Open conversation
      and every other control in the body stand with their right edge
      at the body's right content edge, and every label and caption
      is aligned right.
    - **Machine strings.** A contact page's PeerId, an identity page's
      key fingerprint, a ChannelId, an address and a conversation's id
      line in Details each stand with their left edge at the left
      content edge, with their characters left to right; the same
      holds with the layout set left to right. A value long enough to
      wrap starts every line at that same edge.
    - **Typed and received text.** In a name field and in the
      composer, Latin text stands at the left, Hebrew text at the
      right, and digits alone or punctuation alone at the right (the
      window's start edge);
      once the field is emptied, its caret stands at the right. In an
      address field, text stands at the left from its first
      character; once the field is emptied, its caret stands at the
      left. A received message of one
      paragraph, long enough to wrap to two lines or more, stands at
      its bubble's left text edge when it is Latin, and at its right
      text edge when it is Hebrew. A received message of two
      paragraphs, a Hebrew paragraph then a Latin paragraph, stands
      with both paragraphs at its bubble's right text edge. A received
      message of a Latin paragraph then a Hebrew paragraph stands with
      both paragraphs at its bubble's left text edge. A received
      message whose first paragraph is digits alone and whose second is
      Latin stands with both paragraphs at its bubble's left text edge,
      not at the window's start edge (§7, text of several paragraphs).
      When a field has just been opened empty and nothing has been
      typed in it yet, the caret of a name field and of the composer
      stands at the right, and the caret of an address field at the
      left. A PeerId pasted
      into an empty address field stands at the left, with its
      characters left to right; the same holds with the layout set left
      to right.
    - **Row titles and author lines** (§7, a Chats row's title). In
      every case but one the text is narrower than its area, so that a
      text at the area's left, at its right and at the start edge can be
      told apart. The exception is a row titled with a short PeerId and
      a route. A route is its endpoint's derived name (ADR-0067) and is
      as long as a PeerId, so the title of such a row is wider than a
      row's title area at every width, and that title is always cut. A
      cut title fills its area, so its side cannot be seen; the case of
      this row checks instead, with the layout set left to right and
      right to left alike, that the title is cut with its ellipsis at
      the title's right, the end of a left-to-right title (§7). On the
      Chats list, a row titled with a short PeerId without a route
      and a channel's row ("#" and its ChannelId) each have their title
      at the left of the title's area; a row titled with a Latin
      contact name has its title at the left; so does a row
      titled with a Latin name and its mark ("{name} ({peer})"), with
      the mark at the right of the name. In a channel, a received
      bubble's author line stands at the left of the bubble's text area,
      and the bubble's received body is wider than the author line. The
      same holds with the layout set left to right. A row titled with a
      Hebrew contact name, alone or with its mark, has its title at the
      right of the title's area, with the layout set left to right and
      right to left alike, and the mark stands at the left of the name.
      A row titled with a contact name that has no strong character
      (such as "2026", a name of digits only), whether alone or with
      its mark, has its title at the start edge: at the left with the
      layout set left to right, at the right with the layout set right
      to left, and the mark stands at the right of the name in both
      directions. Each row titled with a contact name, whether the name
      is Latin, is Hebrew or has no strong character, has its title on
      the same side before and after its mark appears, when a second
      contact takes the same name. A mutation that aligns the title or
      the author line by the window's start edge makes the Latin-name
      cases, the case of a short PeerId without a route and the
      author-line case fail right to left. A mutation that decides a
      marked title's side by the drawn title's first strong character
      makes the case of the Hebrew name with its mark fail with the
      layout set left to right. The same
      mutation does not make the marked case of the name with no strong
      character fail: the name and the machine strings inside the mark
      are each isolated in the drawn title, so the drawn title has no
      strong character outside an isolate, and its side is the start
      edge with the mutation and without it. Two other mutations make
      that marked case fail. One holds the title of a name with no
      strong character at the left, and it makes that case fail right to
      left. The other puts the character U+200F RIGHT-TO-LEFT MARK (RLM)
      first in such a title, and it makes that case fail where it checks
      that the name's mark stands at the right of the name. The cases of
      a name with no strong character, alone and with its mark, need
      only a font that draws Latin, and they run by default.
    - **A reply line and an own card row.** A received bubble with a
      reply line, once with a Latin body and once with a Hebrew body,
      has the reply line at the right of the bubble's text area in both
      cases: the reply line is the app's own words (§7). An own card
      row, sent in a conversation, has its photo at the right of the
      card's name, and the name at the side of the name's first strong
      character.
    Check: ui-slint view tests committed in the tree, at a phone width
    and a two-pane width, assert each edge; a frame kept only in a
    session is not a check. The typed and received cases each run with
    Latin text, with Hebrew text, and with a mixed paragraph that
    starts with a Hebrew word and goes on in Latin words (it stands at
    the right). Every case with Hebrew text in it (the Hebrew and mixed
    cases, a Hebrew contact name in a row's title, the reply line over a
    Hebrew body), and each two-paragraph case that has a Hebrew
    paragraph, are ignored by default, as item 26's
    full-width case is: a default run, CI's included, reports them as
    ignored and never counts them as passed. They are run with
    `--ignored` on a host whose fonts draw Hebrew. On a host whose
    fonts do not draw Hebrew, that run fails: the cases were
    asked for and could not be checked. As well as the Latin, Hebrew
    and mixed cases, the name field and the composer are checked with
    digits alone and with punctuation alone. The digits and punctuation
    cases, and the received message of digits alone then Latin, need
    only a font that draws Latin, and they run by default. A mutation
    that decides the side by the first paragraph, whether or not that
    paragraph has a strong character, makes the case of the received
    message of digits alone then Latin fail. The case with emoji alone
    is not in the view tests, because a host's fonts may not draw
    emoji; the phone run checks it. A mutation that stops the panes
    mirroring makes the panes case fail. A view test is not the phone
    run. The same edges are owed in a phone run, in screenshots on the
    Pixel 9a in a right-to-left locale, and this item is not met until
    every case passes in that run. The phone run also
    checks the order of text with no strong character (§7): when "1." is
    typed in the composer, the composer shows the full stop at the right
    of the 1, and once the message is sent, its bubble shows the same
    order. The phone run also checks where a cut title's ellipsis stands
    (§8): a row titled with a Hebrew name too long for its line shows
    the ellipsis at the left of the title, and a row titled with a Latin
    name too long for its line shows it at the right. On origin/main at
    5d717989d the panes did not mirror, a card page's body did not
    mirror (only its bar did), and an identity page's key fingerprint
    was aligned right while its label was aligned left (rust-ui-dev-02's
    measurement in their QUESTION 01a2a429, at 412×915 and 1100×750 with
    Latin text).

    Two phone runs were made on 2026-12-31, on the Pixel 9a. The first
    run, 03:33Z to 03:39Z, on a fresh identity with no conversation,
    is recorded in
    `apps/human-android/device-runs/2026-12-31-pixel-9a-rtl-acceptance-27.md`.
    The second run, 08:34Z to 09:15Z, has no record other than this
    paragraph. It was made on the installed 2de113446: the build of this
    item from #974, without #983 (the mirroring of the Peers pages and
    the banner, merged as 362cf6fa3). It ran at phone width in portrait
    only, once with the layout set left to right, and once set right to
    left with the app's language set to Hebrew. The senders were one
    host profile with six identities, each identity sharing its card.
    The run found these met, each in the direction named: with the
    layout set left to right, a row titled with a Latin name had its
    title at the left; in both directions, a row titled with a Latin
    name and the name's mark had its title at the left, with the mark at
    the right of the name; in both directions, a row titled "2026", a
    contact name of digits only, had its title at the start edge; in
    both directions, a row titled with a Hebrew name had its title at
    the right, with the mark at the left of the name, both judged by
    where the name's missing-glyph boxes stood; with the layout set left
    to right, each row's title stood on the same side before and after
    the name's mark appeared; with the layout set right to left, a row
    titled with a short PeerId and a route had its title cut, with the
    ellipsis at the title's right; a message of emoji alone stood at the
    start edge in its row's preview in both directions, and in its
    bubble with the layout set left to right; with the layout set right
    to left, "1." typed in the composer showed the full stop at the
    right of the 1; with the layout set left to right, a pasted address
    stood at the left; and with the layout set right to left, an
    identity page's body mirrored, and the key fingerprint and the
    PeerId stood at the left. The run found these not met, reported to
    rust-ui-dev-02 (OBSERVATION 01a2cb64): in both directions, a
    received message "1." drew no text in its bubble or in its row's
    preview; no Hebrew letter was drawn anywhere in the app, and each
    showed as a missing-glyph box, so the side of a Hebrew text could be
    seen, but the ellipsis of a cut Hebrew title could not be seen; the
    Contacts list and a contact page's bar put a Latin name's mark at
    the name's left, with no space between them, and the Contacts rows
    did not mirror; before any card had arrived, the rows of four routes
    of one peer were titled with the short PeerId alone, while each
    conversation's bar named its route. As expected on a build without
    #983, the body of the Peers page did not mirror. No other case of
    this item was run in the second run. The cases not run in the second
    run include: the two-pane cases (no rotation was allowed on the
    owner's phone, as architect-cto-01's message 01a2cb3e says); a
    channel post's author line; "2026" with a mark; a cut Latin title;
    the reply line; an own card row; with the layout set left to right,
    a row titled with a short PeerId and a route; the bubble of a sent
    "1."; and the spoken labels (the Android build has no accessibility
    tree). This item stays not met until every case above, including the
    cases not run, is run on a build in which the reported gaps are
    fixed, and passes.

    A third run was made on 2027-01-01, 10:26Z to 11:05Z, on the Pixel
    9a, on the installed 2a8194804: the build of #986, which includes
    #983, and whose human client code is the same as the code of
    origin/main at 2679f57ee. It ran at phone width in portrait only,
    first with the layout set left to right, then set right to left with
    the app's language set to Hebrew. The senders were one host profile
    with five identities: one without a card, two with the same Latin
    name, one with a Hebrew name and one with a name in full-width
    letters. Each of the four other identities shared its card, and each
    card was accepted. The run found these met, each in the direction
    named: in both directions, a received message "1." was drawn in its
    row's preview, with the full stop at the right of the 1; in both
    directions, the bubble of a sent "1." showed the full stop at the
    right of the 1 as well; in both directions, Hebrew letters were
    drawn in the Chats rows and the Contacts rows, and with the layout
    set left to right, Hebrew letters were drawn in a bubble, a card
    offer and the Peers page; in both directions, the ▾ of the identity
    switch was drawn; with the layout set right to left, the Contacts
    rows mirrored, with the avatar at the right, and in those rows a
    Latin name's mark stood at the right of the name, with a space
    between the name and the mark, and a Hebrew name stood at the start
    edge; with the layout set left to right, in the Contacts rows a
    Latin name's mark stood at the right of the name, with a space
    between the name and the mark; in both directions, a Chats row and a
    conversation's bar titled with a Latin name and its mark had the
    mark at the right of the name; and in both directions, a row of a
    route with no card was titled with the short PeerId and the route,
    as the bar of its conversation was. The avatars followed §5.1: two
    characters of the PeerId for a peer with no name, and the name's
    initials for a contact, in the Chats rows and the Contacts rows and
    in a conversation's bar, in both directions, and on a contact page
    with the layout set right to left. With the layout set left to
    right, a name in full-width letters had two full-width initials in a
    row's avatar and in a conversation bar's avatar. With the layout set
    right to left, a contact page's bar titled with a Latin name and its
    mark ("Ada Lovelace" and its mark) cut the name with an ellipsis at
    the name's right and drew the mark whole at the right of the name.
    The bar did what §8 says of an app bar's title: it takes one line
    and is cut with an ellipsis. The run first reported this case to
    rust-ui-dev-02 as a gap (OBSERVATION 01a2d0ee): the title looked
    short enough to fit but was cut, and a blank as wide as two spaces
    stood between the cut name and the mark. rust-ui-dev-02 measured the
    title on a host computer, with the phone's font, width and scale, in
    both directions (REPLY 01a2d111). At the bar title's type size, the
    title needs 283 px and its line is 275 px wide, so the name is cut.
    The blank has three parts: the width of the glyph at the cut, which
    the build drops whole; then the space between the name and the mark;
    then the mark's side bearing. The measurement shows that the run's
    own reading of the title was wrong, and that this case is met. The
    build is not changed for this case: the cut, the bar's title and the
    title's type size all stay as they are. The same measurement shows
    that a Chats row with the same title fits on its line, because the
    row's type is smaller and its line is wider (REPLY 01a2d111). The
    run also reported that, with the layout set left to right, a
    sentence that names an identity drew one space more after the name
    than the text has ("Remove rt ?", "rt  joined"). That
    was not a gap in the build: the names of those identities had been
    typed into the phone with a space at their end, so the space drawn
    was part of the name (as the space at the end of a contact page's
    "Trusted by j455 " was). The third run found no gap. The cases not
    run in the third run include: the two-pane cases; a channel post's
    author line; "2026" with a mark; a Chats row with a cut Hebrew title
    or a cut Latin title; the reply line; an own card row; a sentence
    that names an identity whose name has no space at its end; the
    bubble of a received "1."; with the layout set right to left, the
    body of the Peers page; with the layout set left to right, a contact
    page's bar; and the spoken labels. A case met in the second run and
    not run in the third run is owed again. This item stays not met
    until the following cases are run and pass on a build in which the
    gaps found in the second run are fixed: the cases not run in the
    third run, and the cases met in the second run and not run in the
    third run.

28. **A notice's action, beside or under its message** (§6, the
    notices). Check: ui-slint view tests on the desktop's renderer, left
    to right and right to left, at 14 px and at 28 px text (100 % and
    200 %). Each case with an action is run with the test label "Open
    Peers and add an address" and, where a case says so, with the
    longer label it names: a label of many words that is wider than the
    banner, or a label of one word that is longer than the inner width.
    The banner's inner width is its width minus
    its 12 dp padding on each side.
    1. *Stacked, narrow.* At 360 × 560, the session notice in a
       conversation, and the no-reach notice on Chats: the message's box
       is the banner's inner width; the action's top is 8 dp below the
       message's bottom; the action's end edge is at the banner's inner
       end edge (the right edge in a left-to-right layout, the left edge
       in a right-to-left layout); the whole label is drawn, with no
       ellipsis. At 14 px, a focus ring on a message in the conversation
       is drawn whole
       (`tests/narrow.rs` `a_conversation_stays_inside_a_narrow_window`).
    2. *Stacked, a narrow pane.* At 800 × 560, a wide window whose
       right-hand pane is narrower than 600 dp, with the session notice
       in the pane: the same geometry as case 1. At 1000 × 560, the
       no-reach notice on Chats, in the 280 dp list pane: the same
       geometry as case 1.
    3. *Beside.* At 1000 × 560, a wide window whose right-hand pane is
       600 dp wide or more, with the session notice in the pane: the
       action stands beside the message, at the banner's inner end edge,
       and the message's box ends at least 8 dp before the action. In a
       left-to-right layout, the action's right edge is at the inner
       right edge and the message's right edge is at least 8 dp left of
       the action's left edge; in a right-to-left layout, the action's
       left edge is at the inner left edge and the message's left edge
       is at least 8 dp right of the action's right edge.
    4. *A label wider than the banner.* At 360 × 560 with the label of
       many words: the action's width is the banner's inner width, its
       label is drawn on more than one line, every word drawn and none
       cut, and the action is taller than 48 dp. At 1000 × 560, at
       28 px, with the same label and the session notice in the pane:
       the action's width is half the banner's inner width, its label
       is drawn whole on more than one line, and the message's box is
       the rest of the inner width minus 8 dp. At 360 × 560, with a label
       of one word longer than the inner width: the word breaks at the
       line's end, and every letter is drawn.
    5. *Order.* In every case with an action, Tab reaches the action
       once, and the message is read before the action. The same stops
       come in the same order in both layout directions.
    6. *Room at 28 px and 14 px* (§6, "When the notices on Chats leave
       no room for a row"). In both layout directions, and on
       360 × 560 unless a check names another window. The heights
       depend on the font: the host's Noto Sans and CI's DejaVu Sans
       give different figures, and each figure written here names its
       font. Where a check, or a row of the focus table below, needs
       the notices drawn in one way and the font can give the other at
       the window named, the test sets the window's height by
       measurement, records it with the heights it was set from, and
       asserts first, as a control, that the notices are drawn in the
       way the check needs.
       - In a conversation (§6, "When the notices in a conversation
         leave no room for a message"), at 28 px, with the
         `NetworkDenied` notice stacked and so no composer. The room is
         reported in px, with the height of §6's "one message" (the
         tallest) and the status it was measured with. Before §6 made
         "one message" the tallest, the room was measured with the
         newest message: with the host's Noto Sans, 166 px were left,
         and the newest message of one line needed 102 px, or 112 px
         with its ring's reach (rust-ui-dev-02, REPLY 01a2d683); with
         CI's DejaVu Sans, 97 px were left and 110 px were needed with
         its ring's reach (QUESTION 01a2d5ab). These figures set no
         pass or fail; each check below sets its window's height by
         measurement, as this case's opening says.
         - *Fixed.* In a window 360 dp wide, tall enough that the room
           holds one message with its ring's reach: as a control, the
           notice is fixed under the app bar. Tab to the newest message
           draws it whole, with its ring, under the notice.
         - *In the list.* In a window 360 dp wide whose room is less
           than one message with its ring's reach (360 × 560 with
           DejaVu Sans), and a conversation of at least twenty
           messages: as a control, the notice is the list's last item.
           As the conversation opens, the notice is drawn whole, with
           its action, at the bottom of the list's view, and the
           newest message's bottom edge is in view above it. Tab from
           the newest message reaches the notice's action, drawn whole
           with its ring; Shift+Tab from the action brings focus back
           to the newest message, drawn whole with its ring. With the
           list at its end, a message that arrives is drawn above the
           notice, and the notice stays whole in view. With the list
           scrolled up by ten messages, a message that arrives moves
           nothing on the screen. As the list scrolls from its end to
           its top, every line of the notice is drawn at some scroll
           position. Mutation: the notice as the list's first item;
           the conversation then opens with no notice in view, and
           this check fails.
         - *The tallest message.* In a window 360 dp wide whose height
           the test sets by measurement, so that the room holds the
           newest message of one line in a direct conversation (no
           author line, no reply line, a status of one line) with its
           ring's reach, and does not hold §6's "one message" with its
           ring's reach: the notice is the list's last item. The test
           records both messages' heights and the status it used.
           Mutation: testing the room with the newest message keeps
           the notice fixed there, and this check fails.
         - *Taller than the view.* At 28 px, in a window 360 dp wide
           whose height the test sets by measurement, so that the
           `NetworkDenied` notice is taller than the list's view (the
           notice's and the view's heights recorded), and at least
           twenty messages: the conversation opens with the notice's
           top at the top of the list's view, its message drawn. As the
           list scrolls down, every line of the notice and its action
           is drawn; as it scrolls up, the messages are. A message that
           arrives moves nothing on the screen.
         - *Short.* In the *In the list* check's window, with no
           messages, and then with one message of one line: the list
           does not scroll, the notice stands right after the newest
           message (at the view's top with no messages), and it is
           drawn whole with its action.
         - *Across the test.* At 28 px, with the list at its end, the
           window's height changed from the *Fixed* check's to the *In
           the list* check's and back: after each change the list is
           at its end, and while the notice is in the list it is whole
           in view. The focus cases of this change are in the focus table
           below.
         The test of the first check, ignored on CI while this design
         was owed, is to be rewritten as these checks in rust-ui-dev-02's
         j386 build; until they are built, its ignore names this item
         as not met. The check below that reports the height for each
         locale runs on every font. On the Pixel 9a, the run of this
         item checks the *In the list* case at 200 % text in landscape,
         and, with the offline banner and the keyboard up, that F9's
         steps hold with the offline banner in the list.
       - At 28 px, in a window 360 dp wide whose height the test sets
         by measurement, so that the room that the notices leave holds
         the shortest Chats row (one line each for the name, the last
         message and the time, no badge) with its ring's reach above
         and below, and does not hold §6's "one Chats row" (the time in
         its date form, wrapped, with the badge) with its ring's reach:
         the notices scroll with the list, also while every row of the
         list shows a time of day and no badge. The test records both
         rows' heights and the date it used. Mutation: testing the room
         with the shortest row keeps the notices fixed there, and this
         check fails.
       - At 28 px on Chats, with the no-reach notice above the
         `NetworkDenied` session notice, the build's words for both,
         and enough conversations that the list scrolls at 14 px with
         the notices fixed (at least ten): with the list at its top,
         the no-reach notice is drawn first under the app bar, and the
         session notice below it. Tab from the no-reach notice's action
         reaches the session notice's action, and the list scrolls so
         that the session notice's action is drawn whole, with its ring
         and its whole label. As the list scrolls down from the top,
         the session notice's banner is drawn whole before it leaves
         the screen. Tab from the session
         notice's action reaches the first row, which is drawn whole
         with its ring. Scrolling to the list's end shows the last row
         whole. Shift+Tab from the first row brings focus back to the
         session notice's action, which is drawn whole with its ring.
       - At 14 px on Chats, with the same notices and conversations:
         the notices stay fixed under the app bar while the list
         scrolls to its end.
       - At 28 px, with the list at its top, each notice's banner is
         measured twice. The first time, both notices are shown, and
         they scroll with the list. The second time, the other notice
         is taken away, and the notice that is left stays fixed. With
         the host's Noto Sans it stays fixed at 360 × 560: 253 px are
         left for the list with the no-reach notice alone, and 186 px
         with the session notice alone (figures from REPLY 01a2d309,
         before §6's "one Chats row" was the tallest row). Where the
         notice left alone still scrolls at 560 px (with CI's DejaVu
         Sans, the session notice alone left 68 px), the second time is
         measured in a window of the same width, tall enough that the
         notice stays fixed (360 × 900), because the window's height
         sets neither the banner's width nor its height. The banner has
         the same width, the same x position and the same height both
         times, and each time it stands 12 dp from each side of the
         space.
       - At 915 × 411, a wide window, with the no-reach notice in the
         280 dp list pane, no notice in the right-hand pane, and at
         least ten conversations: at 14 px, the notice stays fixed
         under the app bar while the list scrolls to its end; at 28 px,
         Tab to the notice's action makes the list scroll so that the
         action is drawn whole with its ring, every line of the
         notice's message is drawn at some scroll position of the list
         as the list scrolls down from the top, and Tab from the action
         reaches the first row, which is drawn whole with its ring.
       - At 28 px, the height left for the messages in a conversation,
         as in the first check, is reported for each locale that the
         build ships, with that locale's words.
       - In each way, with at least ten conversations: a drag that
         starts on a notice's message, and one that starts on its
         action, scroll the list; the drag from the action opens
         nothing. With the notices fixed, a tap on a notice outside its
         action opens no row, and the notices stay where they were.
       - A frame-by-frame recording of the swap of the focus table's
         row that begins "Chats at 28 px in a window 360 dp wide whose
         height", on the desktop and on the Pixel 9a: no frame draws
         the session slot empty, and no frame draws the list at its
         top. Owed; a view test does not draw frames.
    7. *The 600 dp boundary.* A wide window whose right-hand pane is
       599 dp wide, and one whose pane is 600 dp wide (each window is
       as wide as its pane plus the 280 dp list and the divider), with
       the session notice in the pane: the first is
       Stacked, as in case 1, and the second is Beside, as in case 3.
    8. *No action.* At 1000 × 560, with a session notice in the pane,
       where the notice has no action: the message's box is the banner's
       inner width.

    | Case | Focus goes to | Check |
    |---|---|---|
    | A conversation open with the session notice and its action, the window resized from 1000 to 800 to 360 dp wide and back, while the action holds focus with its ring | the action, its ring drawn, at each width | view test: Tab to the action, resize, check the focused element and its ring |
    | The same resize while no ring is drawn (after a touch) | focus does not move, and no ring appears | view test |
    | Chats at 360 × 560 with the no-reach and `NetworkDenied` notices, the text size changed from 28 px to 14 px and back, while the session notice's action holds focus with its ring | the action, its ring drawn and in view, at each size, the notices scrolling with the list at 28 px and fixed at 14 px | view test: Tab to the action, change the text size, check the focused element, its ring and that it is in view |
    | The same Chats screen at 28 px, the way the notices are drawn changed by the window's height (360 × 560 to 360 × 900 and back), while the session notice's action holds focus with its ring | the action, its ring drawn and in view, at each height | view test: Tab to the action, resize the height, check the focused element, its ring and that it is in view |
    | The same Chats screen at 28 px, the way the notices are drawn changed by a notice shown or taken away (the session notice taken away and shown again), while the no-reach notice's action holds focus with its ring | the no-reach notice's action, its ring drawn and in view, both times | view test: Tab to the no-reach notice's action, take the session notice away and show it again, check the focused element, its ring and that it is in view |
    | The same three changes (the text size, the window's height, a notice shown or taken away) while no ring is drawn: Tab to the no-reach notice's action, then a pointer press on empty surface (§7), which hides the ring and presses nothing | the no-reach notice's action, focus not moved, and no ring appears | view test |
    | The same three changes while no control in the list or its notices has focus, the list scrolled to its middle first | focus does not move; after each change the list shows its top | view test: scroll the list to its middle, make the change, check the list's scroll position |
    | Chats with the locked notice already shown, alone where the session notice stands, and at least ten conversations, at 28 px, in a window 360 dp wide whose height the view test sets by measurement, so that the room that the locked notice leaves under the app bar is less than one Chats row with its ring's reach, and the notices scroll with the list, and yet the locked notice with its ring's reach above and below fits in the height under the app bar (the test records the window's height and the notice's height); the list scrolled to its end; then a later cancelled prompt makes the locked notice, shown all along, take focus, so that nothing takes the room across the test | the locked notice (its text), scrolled into view with its action, and the locked notice's ring drawn whole | on the desktop, a view test with the locked notice shown by the model; on the Pixel 9a, a run at 200 % text in a split-screen window in which the heights measured on the phone meet both height conditions (the run records the window's width and height and the notice's height, and is blocked, not passed, when no split-screen size on the phone meets both), owed, separate from the unlock note's A16 |
    | The setup of the row above, in a window 360 dp wide whose height the view test sets by measurement so that the locked notice with its ring's reach above and below does not fit in the height under the app bar, and its message with its ring's reach does (the test records the window's height, the notice's height and its message's height); the list scrolled to its end; then a later cancelled prompt makes the locked notice take focus | the locked notice's message, scrolled into view with its ring drawn whole; the notice's action is drawn at some scroll position of the list, and Tab from the message reaches it | on the desktop, a view test with the locked notice shown by the model; on the Pixel 9a, owed with the run of the row above |
    | At 360 × 400 and 28 px, the no-reach notice alone and at least ten conversations, so that the notices scroll with the list (there, the room that the no-reach notice leaves under the app bar is less than one Chats row with its ring's reach); the list scrolled to its end; then the P-up notice, shown by the model, appears where the session notice stands (it never takes focus, unlock note F1) | focus does not move, and the rows in view stay where they were on the screen | view test: check the focused element and each row's position on the screen before and after the P-up notice appears |
    | The window of the row above that begins "Chats with the locked notice already shown", with no notice shown on Chats, so that the room under the app bar is at least one Chats row with its ring's reach; Tab to a row in the middle of the list, its ring drawn; then the locked notice shows and takes focus (the unlock note's F12, after L3's prompt is cancelled at a return; a launch does not fit this setup, because at a launch the Activity is created anew and no row can hold focus before the notice shows), so that its showing takes the room across the test and the notices scroll with the list | the locked notice (its text), scrolled into view with its action, its ring drawn whole; not the row that held focus | on the desktop, a view test with the locked notice shown by the model; on the Pixel 9a, owed with the run of that row |
    | Chats at 28 px in a window 360 dp wide whose height the view test sets by measurement, so that the notices scroll with the list when the no-reach and `NetworkDenied` notices are shown, also scroll with it when the no-reach and P-up notices are shown, and are fixed when the no-reach notice is shown alone (the test records the window's height and each notice's height); at least ten conversations; the list scrolled so that the notices and at least one row are above the view, and the rows below the view are taller together than the `NetworkDenied` notice and taller together than the P-up notice; no control in the list or its notices has focus; then `NetworkDenied` clears and the P-up notice takes its place, in one model update | focus does not move, and each row in view stays where it was on the screen; the list is never at its top | view test: check the focused element and each row's position on the screen before and after the swap |
    | A change of the way the notices are drawn while a screen reader is on, checked three times: once with focus on a Chats row and once with focus on the no-reach notice's action, both while no notice takes focus, and once in the setup of the table row above that begins "The window of", with the change made by the locked notice as it shows and takes focus | in the first two checks, the control that held focus, and nothing is read out again; in the third check, the locked notice, its text read out once, and nothing else read out | the first two checks: each a person's check with Orca on the desktop, owed. The third check: blocked on the desktop, because the desktop's root never reports that authentication is needed (`apps/human-desktop/src/app.rs`, `DesktopOpener::authenticate`) and no test-hooks build shows the locked notice, so only a view test, which has no screen reader, reaches the third check's setup. All three checks on the phone: blocked until TalkBack reaches the app (item 19) |
    | A conversation at 28 px in the setup of case 6's *Across the test* check, the list at its end; Tab to the `NetworkDenied` notice's action while the notice is in the list, its ring drawn; then the window's height changed so that the notice is fixed, and back | the action, at each height, drawn whole in view with its ring; nothing read out again | view test: check the focused element, its ring and its place in the view after each change |
    | The same setup and changes, with Tab to the newest message instead | the newest message, at each height, drawn whole in view with its ring | view test |
    | The same setup and changes, with focus on the newest message and no ring drawn (after a touch) | focus does not move, and no ring appears | view test |
    | A conversation at 28 px, 360 dp wide, with the offline banner, so that the composer is drawn, in a window whose height the view test sets by measurement so that the offline banner is in the list and `NetworkDenied` would be too (the test records the heights); at least twenty messages, the list at its end, the composer holding focus; then the model shows `NetworkDenied`, which takes the offline banner's place in the pane's one slot, and the composer disappears | the `NetworkDenied` notice, scrolled into view as §6's bullet that begins "A notice that takes focus" says, its ring drawn whole; the list at its end | view test with the model's notices; on Android a revoke is expected to end the process (§6, the composer bullet), so on the phone this setup is not reached |
    | A conversation at 28 px in a window 360 dp wide whose height the view test sets by measurement, so that the offline banner, once shown, is in the list (the test records the window's height and the banner's); no notice shown before the banner shows; at least twenty messages, the list scrolled up by ten messages from its end, no control focused; then the model shows the offline banner, which takes no focus | focus does not move, and each message in view stays where it was on the screen | view test: check the focused element and each message's position on the screen before and after the banner shows |
    | On Android, a split-screen or freeform window resized across 600 dp, the action focused by the keyboard | the action, its ring drawn | the Pixel 9a run, owed |
    | On Android, a rotation that takes the space across 600 dp (portrait, about 411 dp wide, to landscape), a conversation open, the action focused by the keyboard | the action, its ring drawn | the Pixel 9a run, owed; blocked while rotation is not allowed on the owner's phone (item 27's second run) |
    | On Android, a fold or unfold that takes the space across 600 dp, the action focused by the keyboard | the action, its ring as it was | owed; blocked, because no test phone folds |
    | On Android, a change of the app's language, which remakes the window, while a conversation is open and its notice's action holds focus | the action, as `design/2026-10-19-android-identity.md` says of a recreation | the Pixel 9a run, owed |
    | A form change while a screen reader is on | the action, if it held focus; nothing is read out again | a person's check with Orca on the desktop, owed; on the phone, blocked until TalkBack reaches the app (item 19) |
    | TalkBack | the same targets as above, the message read before the action | a person's check, blocked until TalkBack reaches the app (item 19) |

    Mutations: drawing every notice beside its message makes case 1
    fail. Deciding the form by `narrow` alone, rather than by the width
    of the space, makes case 2 fail. Rebuilding the action when the form
    changes makes the first row of the table fail. Letting a Beside
    action grow wider than half the inner width makes case 4 fail. A
    boundary other than 600 dp, or "600 dp or narrower" in place of
    "narrower than 600 dp", makes case 7 fail. Keeping the Chats
    notices fixed under the app bar whatever the room for a row makes
    case 6's Chats check at 28 px fail; letting them scroll with the
    list whatever the room for a row makes case 6's Chats check at
    14 px fail. Drawing the banner inside the list's 5 px padding only
    while the notices scroll with the list, or drawing each notice
    twice, once for each way, does not build: the Slint compiler
    refuses both as the binding loop that §6 describes, because the
    way reads the notices' height and the banner would then follow the
    way (rust-ui-dev-02, QUESTION 01a2d5ab). Drawing the banner inside
    that padding in both ways builds, and makes case 6's check that the
    banner stands 12 dp from each side of the space fail. Showing the
    action alone when the locked notice's message takes focus makes
    the focus table's row that begins "The setup of the row above"
    fail.
    Leaving the list where it was when a notice takes focus makes the
    focus table's row that begins "Chats with the locked notice already
    shown" fail; scrolling the list to its top when a notice that takes
    no focus shows makes the row that begins "At 360 × 400" fail.
    Keeping focus where it was when a notice that takes focus shows and
    its showing takes the room across the test makes the row that
    begins "The window of the row above" fail. In a swap, adding the new notice's
    height to the list's scroll position moves every row by the height
    of the notice that cleared, and testing the room between the one
    notice clearing and the other showing sends the list to its top;
    either makes the row for the swap fail. With every notice drawn in
    the Beside form, case 1's geometry fails; the ring in case 1 fails
    only once the Beside action's half-width cap is also removed, so
    the ring alone does not catch drawing every notice in the Beside
    form (rust-ui-dev-02, REPLY 01a2d28b). Counting the list in the
    space only while the list is drawn is a mutation that no check can
    detect, because no notice in the right-hand pane is drawn while the
    list has stepped aside (§6, the *Why* of a notice with an action).
    In a conversation, drawing the notices as the list's first items
    makes case 6's *In the list* check fail, testing the room with the
    newest message in place of §6's "one message" makes its *The
    tallest message* check fail, and scrolling the list to its end when
    a notice that takes no focus shows makes the focus table's row
    for the offline banner in a conversation fail.
    The view tests of this item are in
    `crates/human/ui-slint/tests/narrow.rs` (rust-ui-dev-02's j385 and
    j386, commit 85de69937), each with the mutations it was run
    against in its comment. Three checks written on 2027-01-02 are
    owed by j386: case 6's check of the tallest row, the check of a
    drag from a fixed notice (its message and its action), and the
    focus table's row that begins "The setup of the row above". Case
    6's conversation checks and the focus table's conversation rows
    (written on 2027-01-02, job j469) are owed too, and case 6's
    first check stays ignored on CI until they are built (above). A
    view test is not the phone run. The run on
    the Pixel 9a at 100 % and 200 %, with Android's fonts, is owed, and
    this item is not met until that run is made.
