# Swipe actions on a message row — Android human client

Status: specification for rust-ui-dev to build (`crates/human/ui-model`,
`crates/human/ui-slint`, `apps/human-android`). Written by ux-designer,
2026-10-16. It answers to `architecture/docs/architecture/human-client-ui.md`;
where this file and that one disagree, that one wins and this file is
wrong.

## 1. What the owner asked, and how it was read

The owner, in their words (2026-10-16):

> I want swipe at message
> Swipe right → Keep / Like / Accept
> Swipe left → Discard / Reject / Skip

The app has no reactions and no requests, so "Like", "Accept" and
"Reject" have nothing to act on here (§9). The owner confirmed this
reading on 2026-10-16, through fabric-coordinator:

| kind | the row is | swipe right | swipe left |
|---|---|---|---|
| A | received, read, not kept | Keep | Dismiss (new) |
| B | received, kept | — | Unkeep |
| C | sent, pending or failed | Retry now | Cancel send |
| D | sent, accepted by remote transport | — | — |

The owner also ruled that an Undo on a snackbar is enough, with no
confirmation before Unkeep or Cancel.

## 2. The person's goal

A person reading a conversation on a phone wants to deal with each
message where it is, with one thumb: keep what matters, clear what
doesn't, and retry or take back something stuck on its way out. They
don't want to aim at small buttons. And a stray thumb must never cost
them a message they can't get back.

## 3. Which rows can be swiped, and in which direction

**Rule:** a direction is offered on a row exactly when its action is
legal on that row now. For Keep, Unkeep, Retry and Cancel that means
`UiModel::actions(key)`. Dismiss is offered on every kind-A row except
one whose Keep is still on its way to the store (§8). That includes a
row whose session copy is gone (`UiModel::copy_gone`). There
`actions` is empty, so Keep is not offered, but dismissing needs no copy:
such a row offers the left swipe and the Dismiss menu item, and no right
swipe.
The swipe never decides legality itself. When the model's answer
changes, the swipe changes with it.

- A direction with no action **does not move**. The row does not
  follow the finger that way and nothing is revealed. A row that slid
  and then did nothing would tell the person that something happened
  when nothing did.
- Kind D, and any other row whose actions are empty, does not move
  either way. A vertical scroll that starts on it scrolls as usual.
- **In a right-to-left layout the directions mirror**, the platform
  convention. The owner ruled this on 2026-10-16: "mirror, the platform
  convention". In an RTL locale Keep and Retry are a swipe to the
  **left**, and Dismiss, Unkeep and Cancel a swipe to the **right**. Every
  "right" and "left" in this file is the left-to-right case. The
  icons, the side they show on, and the snackbar follow the layout
  direction.

## 4. The gesture

Distances are in dp. Sizes in the view are logical pixels, which
Slint maps 1:1 to dp on Android. Two words used below:

- **Slop:** the system's touch slop, `ViewConfiguration.getScaledTouchSlop`
  (about 8 dp).
- **Commit:** releasing the finger in a way that carries out the action.

| phase | what starts it | what the person sees and feels |
|---|---|---|
| idle | — | the row at rest |
| tracking | horizontal movement passes the slop, and is larger than the vertical movement at that moment | the row follows the finger 1:1 in an allowed direction. The list stops scrolling for this touch. Under the row, on the side it uncovered, the `swipe-neutral` fill shows, with the action's icon and its label drawn on it in `swipe-on-neutral` (§7) |
| armed | the row has moved at least the larger of 40 % of its width and 96 dp | the action colour fills the uncovered area, and the icon scales up once (100 → 120 %). One haptic tick plays (`HapticFeedbackConstants.GESTURE_THRESHOLD_ACTIVATE`, or `CONTEXT_CLICK` below API 34), once per crossing. Dragging back below the threshold disarms it, with no second tick |
| commit | release while armed; **or** a fling: a release within 100 ms of the first move the row sees, having moved at least 48 dp in the allowed direction from the touch-down point (the press position Slint reports, not where the row first saw a move), armed or not. The rule uses this time window, not a speed, because on Slint 1.18.1 a press inside a scrolling list reaches the row about 100 ms late, so a fling's early moves are never seen (measured by rust-ui-dev-01 on a Pixel 9a, 2026-10-16). A fling whose whole movement ends within about 100 ms of touch-down is not seen in time: the row sees no move before the release. Nothing happens, the row returns to rest, and the person can swipe again or drag more slowly. If the row sees one late move and the release comes within 100 ms of it, the distance from touch-down decides, so a single late move of at least 48 dp is a fling | the row's result, §5 |
| cancel | release while not armed (and not a qualifying fling); a second finger down; the touch cancelled by the system; the list scrolled under the finger | the row springs back to rest (200 ms, decelerate), nothing happens, no snackbar |

Edge rules:

- If vertical movement passes the slop first, the touch is a scroll for
  the rest of its life. It never becomes a swipe.
- The tracking rule is this one, not the toolkit's. Slint 1.18.1's
  `SwipeGestureHandler` starts at 8 px when dx > |dy| / 2, so a drag
  45–63° off horizontal would swipe. Here it scrolls, since this rule
  tracks only below 45°. A row tracks
  its own touch with this rule and the system slop (ruled 2026-10-16
  on rust-ui-dev-01's question).
- Only one row tracks at a time.
- A press on a link that is released within the slop before the
  long-press time is the link's tap. A drag that starts on a link
  passes the slop and is the row's swipe, and the link does not open.
- A press that stays within the slop for the platform's long-press
  time (`ViewConfiguration.getLongPressTimeout`) opens the row's menu
  (§7), on a link as anywhere else in the bubble; the link then does
  not open. A press that passes the slop first is a swipe or a scroll
  and never opens it.
- Once a long-press opens the menu, the rest of that press belongs to
  the menu, never to the row: lifting it chooses nothing and the menu
  stays open; sliding it onto an item and lifting there chooses that
  item (Android's press-drag-release); sliding it sideways tracks no
  swipe and commits nothing.
- While the row's menu is open, touches on it never reach the row: a
  drag that starts on a menu item moves nothing under the menu and
  never tracks or commits a swipe. A press released on the item it
  started on chooses it; one released elsewhere chooses nothing, and
  the menu stays open. A touch outside the menu closes it and is not
  passed to the row (§7).
- A swipe that starts inside the system's gesture inset
  (`WindowInsets.systemGestures`, the back-gesture zone at each edge) is
  the system's and does not track.

## 5. Results

Each result is visible on the row itself and is announced (§7). Every
committed swipe except Retry shows the snackbar (§6).

| kind, direction | on commit | the row afterwards | snackbar text (final; keys in §9) | Undo does |
|---|---|---|---|---|
| A right, Keep | `Intent::Keep { item, from }` as `actions` offers it | slides back to rest. Its status reads Kept and it becomes kind B | "Kept" | the Unkeep of that kept row |
| A left, Dismiss | removes the row from this session's list (new; §8) | slides out, then the space closes (150 ms) | "Dismissed" | puts the row back in the same place |
| B left, Unkeep | `Intent::Unkeep(row)`, at once | slides back to rest. Its status reads "Read, not kept", and it becomes kind A | "No longer kept" | the Keep `actions` now offers on it (`from` is the kept row the Unkeep released, whose content this session holds). The row reads Kept again |
| C right, Retry now | `Intent::Retry(row)` | slides back to rest. Its status is what the facade reports, shown as its waiting status (`waiting_text`): "Still sending, started {age}" while Sending, or "May have reached the peer. Still sending, started {age}" while Unconfirmed, for a row an earlier attempt may have reached (`may_have_reached`). Either text adds the last attempt's problem when one is known, and a post in a channel's conversation shows the channel form of its waiting status (§9, a waiting post). This is the same status as after Retry from the menu | none (nothing to undo) | — |
| C left, Cancel send | `Intent::Cancel(row)`, at once | slides out at once and holds its space; the space closes when the Cancel succeeds, and the row springs back to rest if the hold ends before the Cancel succeeds (§8, a Cancel's answer) | "Sending canceled", or §8's may-have-reached text when `may_have_reached` is true | restores the cancelled pending record itself: everything §8 lists unchanged (both ids, destination, media type, stored payload bytes, attempt count), never a re-serialised copy. It is shown in its old place and sent as a retry of that record (§8) |

**How a row that leaves is drawn.** A message row or a conversation
row leaves the page at one moment: when Dismiss or Hide is committed
(once its slide has ended, for a swipe), or when a Cancel succeeds (§8,
a Cancel's answer). From that moment its content is no longer drawn
and a screen reader no longer finds it, so what the screen shows and
what is read change together. Only its space stays, empty, with the
list's background showing, and that space closes over 150 ms, at once
under reduced motion. Nothing of the row is drawn in the closing
space. When the row is the first row of its day, the day separator
above the row is not part of the row. If the next row becomes the
first row of that day, the separator stays drawn and read, and the
space closes up to the separator. If no row becomes the first row of
that day, the separator stays drawn but is no longer read, and it
closes with the space. A swiped row has already slid out when it
leaves, so only its empty space is seen closing. A row removed without a slide (Dismiss or Cancel from
the menu, or a conversation hidden from its header, §10) loses its
content at once, and then its space closes. "When the row leaves"
means this moment wherever it is used: an anchor leaving the page
(§6), and focus inside the row moving (§7, §10). Why: the rows below
moving up still shows a sighted person where the row was, and the
content and the reading order leave together, as channel-join-leave
acceptance 9e asks ("gone from the conversation at once"). The
alternative built until #958, clipping the content away as its space
shrank, left the row readable for as long as the close ran: a
cancelled post was still read as "Not sent" for 2.3 to 3.5 s on a
loaded host (j263, #894). Undo puts the row back in
its place, as the table says.

**The rule: after any interruption, the state is what the person last
saw confirmed.** Every action runs on commit. Undo is the reverse
action, not a cancelled delay. If the app is killed while a snackbar is
up, the message is as the snackbar said: kept, no longer kept, or
cancelled and not sent again. An earlier draft of this spec deferred Unkeep and
Cancel until the snackbar closed. That fails the rule: a kill left an
unkept message kept, and let a cancelled one be sent after restart,
with nothing saying so (found by rust-ui-dev-01, 2026-10-16).

**What closes the snackbar:**

- its timeout, which waits while the person is on their way to its
  action, never past 2 minutes (§6);
- the person swiping it away;
- another snackbar replacing it;
- leaving the conversation;
- the app going to the background or being killed.

Once it closes, the Undo is gone. The action itself has already
happened.

## 6. The snackbar

- At the bottom of the conversation, above the composer, never
  covering the composer. While network access is withheld no
  composer is drawn (look spec §6), and the snackbar sits where look
  spec §7 puts it then: 12 dp above the bottom of the safe area. Tab
  and the screen reader reach it where it is drawn: after the last row,
  and before the composer, or before the line a channel shows in its
  place (channel-join-leave §6.4, §7.3, §8). One at a time. A new
  swipe's snackbar replaces the old one, and the old one's Undo goes
  with it. A Cancel's snackbar
  waits for the facade's answer (§8), and until then the old snackbar
  stays, with its Undo. The old snackbar is replaced when the Cancel
  succeeds. It stays if the Cancel is refused, with one exception: a
  Cancel the client refuses because too many are waiting has a
  snackbar of its own, with no action, and that snackbar replaces an
  old snackbar without an action (§8). If the Cancel's
  success arrives while a newer snackbar with an action is shown (the
  person took another action after the Cancel), that newer snackbar
  stays, with its action. That action is either an Undo or a channel's
  Try again (channel-join-leave §7.3): when a Leave fails after the
  Cancel was issued, its "Leave failed" snackbar stays, with its Try
  again. With either action, the Cancel's success is only announced,
  with §8's words, and has no snackbar and so no Undo. A newer snackbar
  without an action, such as the refusal's, has no Undo to lose, so
  the Cancel's snackbar, with its Undo, replaces that newer
  snackbar. If the newer snackbar, with an action or without one, has
  already closed when the success arrives and the person is still in
  the conversation, the Cancel's snackbar shows as usual. If they have
  left the conversation, the success is only announced, with no
  snackbar and no Undo. A late answer never takes away the action of
  a snackbar opened by something the person did later.
- Shown for 6 s, or for `AccessibilityManager.getRecommendedTimeoutMillis(6000,
  FLAG_CONTENT_TEXT | FLAG_CONTENT_CONTROLS)` if that is longer (TalkBack
  users get the time their setting asks for). It is never shown for more
  than 2 minutes, the longest the platform setting offers.
- **Its time waits while the person is on their way to its action.**
  This holds for every snackbar with an action (an Undo, or
  channel-join-leave §7.3's Try again), on every page and platform
  that shows one; it is how a person who moves by keyboard or a screen
  reader gets more than 6 s on the desktop, which has no recommended
  timeout to read (rust-ui-dev-01's OBSERVATION 01a27180):
  - its **anchor** is the control the action put focus on (§7), or,
    where the action moved none, the control holding focus as the
    snackbar appears. A touch that swiped a row moves focus only when
    focus was in that row
    (§7), so a touch swipe's anchor is wherever focus is after it (the
    composer, for example);
  - **an anchor that leaves the page** while the snackbar shows is
    replaced at once. An anchor leaves the page when it is removed
    from the page. For example, the person cancels a pending row, then
    takes another action before the Cancel is answered, and that
    action's snackbar has its anchor on the pending row. The row leaves
    when the Cancel succeeds, and that newer snackbar stays (§6's first
    bullet; §8, a Cancel's answer). A row has not left before its
    Cancel succeeds, even when the Cancel slid it out: it holds its
    space and stays in the reading order (§8). A control scrolled out
    of view
    has not left the page, and stays the anchor. The new anchor is:
    - where focus was on a control that leaves with the anchor (the
      anchor itself, or another control of its row, such as a link),
      or in a menu opened from such a control: the control that the
      page's focus rule then moves focus to (§7 for a row);
    - where focus was anywhere else, or nowhere: the control that is
      still on the page, on the action's side of where the anchor
      stood, and nearest to the anchor's old position in the reading
      order (the bullet on the span, below, defines the reading
      order). The span then keeps its place, without the controls
      that left. Where the new anchor is the action itself, the span
      is the snackbar and its action.
      In this case the anchor's leaving, with nothing else, never
      starts or stops the time: focus outside the span stays outside,
      and focus inside stays inside;
  - **an anchor that comes back** where it was while the same
    snackbar shows is the anchor again. No flow in this spec brings a
    removed anchor back while its snackbar shows: a refused Cancel
    never removed its row (§8). The rule applies to any later flow
    that brings an anchor back, and only a unit test checks the rule
    (§11 item 24);
  - its **span** is the snackbar, its action, its anchor and every
    control between the anchor and the action in the reading order,
    from whichever of the two comes first to the other. The reading
    order is the order in which Tab and the screen reader reach the
    controls, not where they are drawn. In most cases the anchor comes
    first, and the span runs from the anchor to the action. Where the
    anchor comes after the action, the span runs from the action to
    the anchor. For example, an identity's page draws its overflow
    button in the app bar, but Tab reaches the button last on the page,
    after the snackbar's Undo (identities §11). Turn off, chosen from that
    overflow, leaves focus on the button (contact-cards §9, item 1),
    so the span of Turn off's snackbar is the snackbar, its Undo and
    the button. Where nothing
    holds focus as the snackbar appears, the span is the snackbar
    alone;
  - the time runs only while focus is outside the span (on a control
    before the span, one after it, or off the page) and the
    pointer is off the snackbar; each time both become true, the time
    starts from its full length, and it stops as soon as either is no
    longer true.
    An action shown disabled that still takes focus (contact-cards
    §5.2, "While a change runs") is in the span. Focus on an item of an
    open menu counts as focus on the control that opened the menu, as
    §7 says of a row's menu: a menu opened from a control in the span
    is in the span, and one opened from a control outside it is
    outside;
  - the desktop window losing the system's focus changes nothing: the
    focus inside the window is what counts;
  - whatever focus and the pointer do, it closes 2 minutes after it
    appeared, as by its timeout; on Peers, neither time runs while its
    action is held by an awaited change (add-a-peer §5.2);
  - the wait holds back only the timeout: every other closer (§5)
    closes it as before.

  For example, on the desktop, Dismiss from a row's menu puts focus on
  the next row (§7); that row, the rows after it, the snackbar and its
  Undo are the span. So the person can Tab to the Undo, or let Orca
  read on, at their own pace for up to 2 minutes. Shift+Tab to a
  control above that row starts the 6 s. Tab on from the Undo to the
  composer, or to the line a channel shows in its place, also starts
  the 6 s.
  On an identity's page after Turn off, Shift+Tab from the overflow
  button reaches the Undo, which is still in the span. Tab on from the
  button to the next control that Tab reaches starts the 6 s.
  Shift+Tab from the Undo to the control before it also starts the
  6 s.
  In a conversation, Tab reaches the app bar before the rows, and so
  before the snackbar. In the app bar it reaches the back arrow (in
  the narrow layout), the title, then the overflow button, "More
  options" (look spec §6). A channel's "Leave failed" snackbar
  (channel-join-leave §7.3) leaves focus on that overflow button
  (channel-join-leave F13). The span therefore runs from that button
  to the snackbar's Try again, with every control that Tab reaches
  between them: any notice under the app bar, start-window's rows at
  the top of the conversation, and all the other rows. The snackbar
  waits while focus is on any of them. Its time runs with focus on
  the back arrow, on the title, or on the control after the snackbar
  (the composer, or the line a channel shows in its place).
  contact-cards §5.4.2's Accept follows this rule; its span starts at
  the confirmation row, where Accept puts focus. A snackbar with no
  action is outside this rule: add-a-peer §5.7, android-identity §5's
  copy snackbar and §8's refused Cancel (too many waiting) say how long
  those stay.

  Why: a keyboard walkthrough of the desktop conversation (by its
  focus rules, not a run) gives at least one Tab stop for each row
  after the action's row, all before the Undo: in any long
  conversation, a fixed 6 s ends before the person reaches the Undo.
  WCAG 2.2.1
  (Timing Adjustable) asks that a limit can be turned off, adjusted or
  extended; the wait extends it while the person heads for the action,
  without asking them anything, up to 20 times the 6 s. A person who
  needs more than 2 minutes still loses the snackbar's Undo: the
  row's menu stays their way back where the action has a reverse there
  (Keep and Unkeep). The cap and that residual are §9's.
- Its Undo is a button with a touch target of at least 48 × 48 dp,
  reachable by TalkBack and by a hardware keyboard.
- An Undo restores exactly the state before the swipe. Two undos in a
  row are not possible, since one snackbar holds one action.

## 7. Equivalents for anyone who cannot swipe

Every swipe is a shortcut. Nothing is reachable only by a gesture.

- **The row's menu.** (Revised 2026-10-19 by the Android review's F2,
  `design/2026-10-19-android-review.md`; until then each row showed its
  actions as buttons at rest.) A row at rest shows its bubble and status
  only. Its actions are in a Material menu anchored to the bubble: kind
  A offers Keep and **Dismiss**, kind B Unkeep, kind C Retry and Cancel,
  in that order, and every row Show source last. Choosing an item gives
  the same result, the same snackbar and the same Undo as the swipe.
  The menu opens by:
  - a long-press on the bubble (§4's edge rules), with one haptic tick
    (`HapticFeedbackConstants.LONG_PRESS`) as it opens;
  - Enter, the Menu key or Shift+F10 on the focused bubble;
  - a secondary click on the bubble, on the desktop;
  - the bubble's accessible default action (TalkBack's double-tap, a
    desktop screen reader's activate).
  It opens with focus on its first item. It closes on Escape, Back or a
  tap outside it, with nothing done and focus back on the bubble. A
  link in a bubble stays a direct tap, and stays its own focus stop
  after the bubble's. The desktop and Android share this one
  interaction; neither keeps buttons at rest.
- **Touch targets.** Every menu item and the snackbar's Undo have a
  target of at least 48 × 48 dp (Android's accessibility guidance;
  stricter than WCAG 2.5.8, whose minimum is 24 × 24).
- **TalkBack.** A one-finger swipe with TalkBack on is TalkBack's
  navigation and never reaches the row, which is correct. The person
  opens the menu with the bubble's default action. Each item's label
  names the action. The bubble's description names the message, its
  author and time, as the row's existing labels do, and its role tells
  that it can be activated. If the toolkit later offers custom
  accessibility actions, Keep, Dismiss, Unkeep, Retry and Cancel go on
  the bubble as well. That is optional, not required for acceptance.
- **Announcement.** Every result in §5, by swipe or menu, and every
  Undo, is announced through the existing polite live region, with the
  same words as the snackbar ("Kept", "Dismissed", "No longer kept",
  "Sending canceled" or §8's may-have-reached text, and "Action undone"
  for an Undo; §9).
- **Focus.** Every case below, and those in §8 and §10, is listed with
  its check in §11 item 21, the one focus table. A row's **first
  control** is its bubble, the row's one focus stop besides its links
  (revised 2026-10-19, F2; before, it was the first action button). A
  link in the message's text is never the first control. A row's
  **first remaining control** is the same bubble, which never goes
  while the row is in the list. Choosing a menu item closes the menu
  before any rule below applies, and focus on an item of a row's menu
  counts as focus inside that row. Whenever a rule below moves
  focus, the control that takes it is scrolled into view. When focus
  stays where it was, nothing scrolls.
  - A Cancel removes its row only when it succeeds (§8, a Cancel's
    answer). Until then the row stays in the reading order, slid out
    or not, and focus stays where it was. After a Cancel chosen from
    the menu, focus is on the row's first control.
  - After Dismiss or Cancel removes a row, focus moves only if it is
    inside that row when the row leaves (keyboard, switch access or
    TalkBack focus). It goes
    to the next row's first control, or the previous row's if it was
    the last. A touch that swiped the row does not by itself move
    focus: focus moves only when it is inside that row as the row
    leaves. When focus is anywhere else, it stays where it was, and the
    list does not jump to bring a control into view.
  - When the last row of a conversation goes and focus was inside it,
    focus goes to the conversation's header title (the conversation's
    name, at the top of its screen). It never goes
    to the composer, which would open the keyboard unasked. Never to the
    top of the list, never lost.
  - After an Undo, focus goes to a row's first control: the restored
    row after an Undo of Dismiss or Cancel, and the same row after an
    Undo of Keep or Unkeep.
  - After an Undo the store refuses, the snackbar closes under the
    focus, so focus goes where the action itself sent it. A refused
    Undo of Cancel goes to the next row, or the previous one if it was
    the last, or the conversation's header if no row is left.
    Dismiss's Undo writes nothing, so it cannot be refused.
    A refused Undo of Unkeep goes to that row's first control, since
    the row is still in place.
  - After Keep or Unkeep from the menu, the menu closes and focus goes
    to that row's first control. After Keep or
    Unkeep by a touch swipe, focus stays where it was, unless it was
    inside the swiped row. Then it also goes to that row's first
    control.
  - After Retry by swipe, focus stays where it was; after Retry from
    the menu, it goes to that row's first control.
  - After Show source from the menu, the menu closes and focus goes to
    that row's first control. When the source closes, focus is on that
    row's first control too.
  - **When a row's status changes its actions** without the person
    acting (a pending row accepted by the remote or the local transport
    offers neither Retry nor Cancel) while its menu is open, the menu
    closes and focus goes to that row's first remaining control
    (above).
  - **When the snackbar closes while its Undo holds focus**, the focused
    control is gone, whatever closed it: its 2 minutes (§6: the
    timeout itself waits while the Undo has focus), a swipe-away, a
    newer snackbar, an arrival (§8, §10), or the app going to the
    background (§5). Focus goes to the row that the closing snackbar's
    action was about: to its first control if the row is still in the
    list (Keep, Unkeep, a dismissed message that came back). If the row
    was removed, focus goes where it goes after a removal: the next row,
    else the previous one, else the conversation's header title. On the
    Chats list it goes to the conversation's row, or its place in the
    same way. Leaving the conversation closes the snackbar too, and
    focus then goes where leaving the conversation puts it from any
    control (look spec §5, "Back to Chats"): that conversation's row on
    the Chats list, or the "Conversations" heading when the
    conversation has no row there.
  - **Two headings become focusable.** The conversation's header title
    and the Chats screen's "Conversations" heading
    (`UiText::Conversations`) are plain text today, which keyboard focus
    cannot reach. Each becomes a focus target with no action: it takes
    keyboard and TalkBack focus and reads its text. Nothing happens when
    it is activated.
  - **Every focus target here draws a visible focus indicator** when it
    holds focus while the person uses the keyboard (look spec §7 says
    when the ring shows, and that a touch or a pointer press hides
    it): every bubble, every item of a row's menu, every button,
    every link in a message's text, each conversation row, and the
    two headings. Today a conversation row and the headings draw nothing
    for focus, and a button only thickens its border by 1 px in the same
    colour, so a person cannot see where focus is (seen on the Pixel 9a,
    2026-10-16). The indicator is a ring with a contrast of at least 3:1
    against what it sits on. Its look is in
    `design/2026-10-16-android-look.md` §7 (InterWeave #293, in the
    merge queue on 2026-10-17), and this spec's item 22 checks it.
- **Reduced motion.** When the system's animator duration scale is 0
  ("Remove animations"):
  - the row still follows the finger, since direct manipulation is not
    animation;
  - spring-back, slide-out, space-closing and icon scaling are instant;
  - the haptic tick still plays.

  The scroll that brings a newly focused row into view is not a motion
  of the swipe. The look spec owns that scroll
  (`design/2026-10-16-android-look.md` §7, Motion), and under "Remove
  animations" it is instant as well.
- **Colour is never the only signal.** The armed state is shown by the
  colour **and** the icon's scale **and** the haptic tick. Before
  arming, the icon has a label beside it, so the direction's meaning
  can be read.
- **Colour and icon roles.** These are new entries that rust-ui-dev
  adds to `global Palette` in `crates/human/ui-slint/ui/app.slint`. The
  palette and the icons are rust-ui-dev's until a brand-comms holder is
  placed in this repository (the remits, InterWeave#282). Each must
  meet its contrast in every theme the app draws:

  | role | what it is | contrast it must meet |
  |---|---|---|
  | `swipe-neutral` | the fill behind a row before arming | ≥ 3:1 against the row's own background, so the uncovered area reads as one (WCAG 1.4.11) |
  | `swipe-keep` | the armed fill for Keep | — |
  | `swipe-remove` | the armed fill for Dismiss, Unkeep, Cancel and the conversation hide | — |
  | `swipe-retry` | the armed fill for Retry | — |
  | `swipe-on-fill` | the icon and label drawn on the three armed fills | icon ≥ 3:1 (WCAG 1.4.11) and label ≥ 4.5:1 (WCAG 1.4.3) against each fill |
  | `swipe-on-neutral` | the icon and label drawn on `swipe-neutral` | the same, against `swipe-neutral`. In the dark scheme the neutral fill must be light to hold 3:1 against the bubbles of `design/2026-10-16-android-look.md`, so its label is dark there (that spec's §3) |

  The armed fills need no contrast against each other or against
  `swipe-neutral`, because colour is not the only signal of arming
  (above).

  Icons, one per action: Keep, Dismiss, Unkeep, Retry, Cancel, and the
  conversation hide (Dismiss's icon may serve). The shapes are
  rust-ui-dev's to choose, from a source whose licence the repository
  accepts. Each is decorative beside its label, so it carries no
  accessible name of its own.

## 8. Edge cases

- **The row's state changes under the finger.** For example, a pending
  row is accepted by the remote while it is tracking. The swipe is
  re-checked against `actions` at commit. If the action is no longer
  legal, the row springs back and nothing happens. There is no
  snackbar and no announcement of its own: the row's status label
  already shows what changed, and is announced as any status change
  is. A menu item whose action is no longer legal is gone from the menu, so
  a TalkBack user cannot reach this case.
- **Cancel of an attempt already in flight.** The client cannot know
  whether that attempt reached the receiver. The facade reports a
  cancelled row as `Cancelled { may_have_reached }` and nothing after
  it (TRANSPORT.md, Cancellation). So:
  - the snackbar text is chosen by `may_have_reached`, from the
    snackbar's own keys in §9 and not from the row's status labels:
    "Sending canceled" (`ConfirmSendingCanceled`) when it is false, and
    "Sending canceled, may have reached the peer"
    (`ConfirmSendingCanceledMayHaveReached`) when it is true, or, in a
    channel's conversation, its channel form (§9, a post to a
    channel);
  - there is no "accepted while cancelling" case. An earlier draft
    had one, but nothing reports it (architect-cto, InterWeave#284).

  The status words are never "delivered", "read" or "seen"
  (`human-client-ui.md` §5).
- **Undo of Cancel restores the record (a new row id, the same message).** architect-cto
  ruled this on 2026-10-16, and wrote it into `human-client-ui.md` §6
  and §13 in InterWeave#284 (merged 2026-10-16):
  - the undone cancel restores the pending record unchanged: its app
    message id, its transport message id, its destination selector, its
    media type, its stored payload bytes and its attempt count. It is
    never a re-serialised or re-identified copy. A new row id is
    expected. The attempt count matters because after a restart the
    client rebuilds `may_have_reached` from it (RETENTION.md §2,
    conformance case 16, InterWeave#284). A restore with no attempts
    would wrongly say the cancelled attempt never reached the
    receiver;
  - the receiver deduplicates a direct message by ADR-0019's key: the
    mode, the source peer and endpoint, the destination selector and the
    transport message id, with the content fingerprint (media type and
    payload bytes) checked against the entry. The restored record
    carries the selector, the transport message id, the media type and
    the bytes unchanged. The source peer and endpoint are the sender's
    own and do not come from the record. If
    an attempt was admitted at the receiver before Cancel ran and
    only its answer was lost, the undone send is answered from the
    receiver's deduplication entry while that entry exists. The entry is bounded
    by its TTL and by eviction, and never survives the receiver's
    restart (ADR-0019). The restored record may go out long after the
    snackbar, and once the entry is gone the receiver may present the
    message again, as for any retry. The client never claims
    exactly-once (RETENTION.md §2);
  - what the session holds for that Undo is the record (both ids and
    the bytes), not the rendered text.
  If the facade or store cannot restore a cancelled record under its
  old ids, rust-ui-dev returns this point to ux-designer before building
  the Cancel swipe.

  **The Undo of Cancel waited on InterWeave#284, which landed on main
  on 2026-10-16 (d7634b3d).** That PR wrote the restore into
  RETENTION.md §2:
  the undone cancel enters the diagram again at Send for the same
  message, with the cancelled record's identities, durable before any
  attempt. It adds no new edge or state, and conformance case 16 tests
  it. The restore is offered only while the session still holds that
  record. When it does not, Cancel's snackbar shows no Undo, as for
  Unkeep after `copy_gone`. The cancelled row itself stays terminal
  (`OutboundStatus::is_terminal`): the restore is a new row, so
  nothing about the old one changes.
- **Unkeep when the session no longer holds the content.** If the
  session's copy of the message is past its bound (`UiModel::copy_gone`),
  Keep is not offered after the Unkeep, so there is nothing for an Undo
  to restore. The snackbar then shows "No longer kept" with **no** Undo,
  never an Undo that fails. A missing Undo is honest. A failing one
  breaks the promise the Undo button makes (ruled 2026-10-16 on
  rust-ui-dev-01's question).
- **A Cancel's answer.** (Revised 2026-12-14. Before this revision,
  this point said that the row's space closed before the answer and
  opened again on a refusal. The client never built that: it holds the
  space (rust-ui-dev-01's QUESTION 01a27377), and the hold is now the
  rule.)
  - A row swiped to Cancel slides out at once, so the release feels
    immediate, and it holds its space: the space stays open. The row
    stays in the list
    and in the reading order until the Cancel succeeds. A Cancel
    chosen from the menu does not slide the row.
  - **Success**: the row leaves the page, and its space closes, as
    §5 says (how a row that leaves is drawn). The Cancel's snackbar (either
    text of the point "Cancel of an attempt already in flight", above)
    is shown only now, as §6's first bullet says.
  - **The hold ends** at the first of three events: the Cancel is
    refused (by the store, or by the client because too many Cancels
    are waiting, below), another result shows, or no answer has come by the time
    given below. "Another result" means any new result, whatever caused
    it. That includes another action's result or refusal, and also a
    result no person asked for, such as one of the person's own card
    rows being withdrawn when its identity is replaced (identity-key
    §5.3, step 3). The row then
    springs back to rest, in its true state. A refusal or another
    result springs it back at once. With no answer, the row
    starts to spring back no sooner than 1.5 s and no later than 2 s
    after the commit. The row is drawn in whatever state the facade
    reports by then. It is still pending in the transport, so it may
    already be Sending, or accepted by the remote transport. No mark is
    added.
    The spring-back itself is not announced: nothing has been done
    yet, and the answer is announced when it comes. Only a person who
    swiped by touch sees the slide, and §8's first point (the row's
    state changes under the finger) also springs a row back without
    announcing it. This is a heuristic
    judgement (visibility of system status: the row says what is
    true), read from the code, not tested with people.
  - **A success after the spring-back** removes the row at the moment
    of the success, as above.
  - **Refused** (storage degraded or full; `TransportClient::cancel`
    answers `StorageUnavailable`, and the row stays pending): the row
    is at rest, or springs back to it, in the state the facade reports.
    No snackbar is shown. The existing storage notice and refusal
    announcement apply.
  - **Focus** through the wait and through a refusal is as §7 gives:
    after a swipe it stays where it was, and after a Cancel chosen from
    the menu it is on the row's first control. The row never left, so
    nothing has to give focus back.
    On a success, focus moves as §7 says, judged at the moment the
    Cancel removes the row. If the person has left the conversation by
    the time the answer arrives, focus stays where it is, and a success
    or a refusal is only announced (§6's first bullet).
  - **A second Cancel while the first waits.** (Decided 2026-12-22.
    Until then this point was left open, because what the facade
    answered to a second Cancel had not been read. rust-ui-dev-01
    reported it in INFO 01a29e95: the second Cancel never reaches the
    facade, so the facade gives no answer to it.)
    - While its first Cancel waits, the row still offers Cancel, by
      swipe and from its menu, whether it slid out and sprang back or
      never slid because its first Cancel was chosen from the menu.
      This was read from the code at commit 508eb7c69: the model's
      `offers` check lets a second Cancel through from any source. At
      508eb7c69 the count of Cancels in flight was checked before the
      duplicate. Starting with commit 884f3e61f on rust-ui-dev-01's
      branch, the row's own waiting Cancel is checked first: the second
      Cancel is dropped as a duplicate before the count is looked at,
      and nothing is logged for that Cancel. With the count at its
      limit, the app-core test
      `a_second_cancel_at_the_limit_sends_nothing_and_shows_nothing`
      checks that the second Cancel is not sent and brings no result
      and no snackbar, and that nothing is logged. The person sees
      nothing sent and no result. A first Cancel refused as too many
      tells the person (the point "A first Cancel
      refused because too many are waiting", below); a second never
      does. No view test checks the menu. A second Cancel is the
      same Cancel as the first, not a new one: nothing more is sent, and it brings no snackbar,
      announcement or result of its own. The first Cancel's answer is
      the one answer for both.
    - By swipe, the row slides out again and holds its space, as for a
      first Cancel. This hold ends as the first hold does: at the
      first Cancel's answer, at another result, or at the bound,
      counted from this second commit. From the menu, nothing changes
      until the answer comes, as for a first Cancel chosen from the menu.
    - Why Cancel stays offered: a second Cancel gives the same feedback
      as a first, and a Cancel of the row really is still waiting, so
      the hold tells the truth. Removing Cancel would take an action off
      the row with nothing to say why, and a left swipe would then do
      nothing. This is not like Dismiss while a Keep is on its way
      (the point "Dismiss is session-only", below): that Dismiss would
      undo what the person just asked for, but a second Cancel asks for
      the same thing again. This is a heuristic judgement (consistency,
      and visibility of system status), not tested with people.
  - **Retry while a Cancel of the same row waits.** Retry stays offered
    and is sent. Commands are carried out in the order they were sent,
    so the Cancel is answered first. If the Cancel succeeds, the row
    is cancelled, and the Cancel's result is shown as for any Cancel.
    The Retry then finds no row and shows nothing. The Cancel was
    asked first, so the Cancel stands. The Cancel snackbar's Undo puts
    the message back and sends it again, so the Undo is the way back.
    If the Cancel is refused (storage), the row stays pending, and the
    Retry acts as any Retry does (read from the code, not run). This is
    a hypothesis: a person who chose Retry after a Cancel accepts the
    Cancel's result, with its Undo, as the answer. It is disproved if a
    person is seen to expect the message to be sent.
  - **A commit that brings no answer** of its own is held until the
    bound, unless another result ends the hold first, or, for a second
    Cancel, the first Cancel's answer. Two cases are known: a second
    Cancel (above), and a row that stopped offering Cancel between
    being drawn and the commit. (Until 2026-12-24 a third case was
    listed here: a first Cancel the client refused because too many
    Cancels were already waiting, which showed nothing. The next point
    replaces it.)
  - **A first Cancel refused because too many are waiting.** (Decided
    2026-12-24, from rust-ui-dev-01's REPLY 01a2a76a, which read the
    case as built: the Cancel was never sent, only logged, and the row
    slid out, held to the bound and sprang back, so it looked like a
    Cancel still waiting.)
    - **When.** The person chooses Cancel on a row, by swipe or from its
      menu, while no Cancel of that row is waiting, and the client
      already has as many Cancels waiting for an answer as it can hold
      Undo records for. The limit is app-core's, and its test
      `cancels_in_flight_stay_within_what_can_be_held` pins it; this
      file does not repeat the number. Only answers that stop coming
      (a stalled service) can reach it.
    - **What happens.** Nothing is sent, and the row stays pending in
      the state the facade reports. This is a refusal, so it ends the
      hold at once, as a refusal by the store does (the point "The hold
      ends", above): by swipe, the row slides out at release and springs
      back at once, never held to the bound. From the menu, the row does
      not change.
    - **What the person is told.** A snackbar with no action, and the
      same words announced politely. What it must say: the message was
      not canceled; it is still waiting to be sent, as its status says;
      Cancel can be chosen again later, once earlier cancels have been
      answered. The English: "Not canceled, still waiting to be
      sent. Too many other Cancels have not finished yet. Choose
      Cancel again after one of them has finished." (key
      `CancelRefusedTooMany`, §9). The words name no peer, so a post
      in a channel's conversation uses the same words.
    - **How long it stays.** It is timed as add-a-peer §5.7 times a
      snackbar without an action: at least 10 s, longer where the
      platform's accessibility timeout asks for it, and it does not
      close while focus or the pointer is on it. Whatever focus and the
      pointer do, it closes 2 minutes after it appeared, as §6 caps a
      snackbar. Every other closer of §5 closes it.
    - **Another snackbar already shown.** If a snackbar with an action
      (an Undo, or channel-join-leave §7.3's Try again, as §6 counts
      them) is shown when the refusal comes, that snackbar stays, with
      its action, and the refusal is only announced. A refusal never
      takes away an earlier snackbar's action, just as a late answer
      never takes away the action of a snackbar opened by something the
      person did later (§6's first bullet). A snackbar without an action
      is replaced by the refusal's. When the action stays, a
      sighted person who does not use a screen reader sees no words
      about the refusal. After a swipe by touch they see only the row
      springing back at once, unlike the delayed spring-back of a Cancel
      still waiting. After a Cancel chosen from the menu they see
      nothing at all: the row does not change, as for a Cancel still
      waiting. This residual is accepted, for every kind of Undo and for
      a channel's Try again. The Undo of a Dismiss or of a Cancel is the
      only way back for that message. Keep and Unkeep have their reverse
      in the row's menu, and after a failed Leave, Leave channel can be
      chosen again from the conversation's overflow. Even so, a single
      rule for every snackbar action makes the snackbar predictable: a
      refusal never takes the action away. For Try again the rule also
      leaves the snackbar's words on screen: after
      `LeaveFailedMorePending` those words tell the person why the Leave
      dialog opens again with new counts. These reasons outweigh showing
      the refusal's words in a case that only a stalled service reaches.
    - **A Cancel that succeeds while the refusal's snackbar shows.** An
      earlier Cancel still waiting may succeed while the refusal's
      snackbar is shown. That Cancel's own snackbar then replaces the
      refusal's, with its Undo, as it replaces any newer snackbar
      without an action (§6's first bullet).
    - **Each refusal tells the person again.** A second refused Cancel,
      of the same row or another, shows the refusal again: its snackbar
      replaces a refusal snackbar still shown, with its time from the
      start, and the words are announced again.
    - **Focus** is as for any refused Cancel (§7): after a swipe it
      stays where it was, and after a Cancel chosen from the menu it is
      on the row's first control. The snackbar takes no focus.
    - **A row whose own Cancel is waiting never shows this refusal.** A
      second Cancel of that row is the same Cancel as the first (the
      point "A second Cancel while the first waits", above), even when
      the count is at its limit. Its row holds again, and nothing is
      shown, because that row's Cancel really is still waiting and "Not
      canceled" would be untrue. Starting with 884f3e61f, the code
      checks the duplicate before the count (at 508eb7c69 it checked
      the count first); which check comes first is rust-ui-dev's, as
      long as the person sees this.
    - Why: the row's spring-back alone cannot tell a refused Cancel
      from one still waiting, and the person would believe the message
      is being canceled. Telling them keeps the rule that the state is
      what the person last saw confirmed (§5). This is a heuristic
      judgement (visibility of system status; help users recognise,
      diagnose and recover from errors), not tested with people.
- **Undo of Cancel when the store refuses the restore** (storage
  degraded or full, RETENTION.md §4):
  - the row stays cancelled, and nothing is sent: a send never goes out
    without its durable pending record (RETENTION.md §2);
  - the snackbar closes, and the existing storage notice and refusal
    announcement apply;

  If Cancel succeeds while storage is already degraded, its snackbar
  shows no Undo, since a restore could not be written. A missing Undo
  is honest; a failing one is not (as for Unkeep above).
- **Unkeep refused by the store** (`Store::unkeep` fails, and the
  facade passes it on as a failure):
  - the row springs back to rest, still kept, and no snackbar is shown;
  - the existing storage notice and refusal announcement apply;
  - focus stays where it was.
- **Undo of Keep refused** (the Unkeep that undoes a Keep fails):
  - the row stays kept, and the snackbar closes;
  - the existing storage notice and refusal announcement apply;
  - focus goes to that row's first control.

  The person is told that it is still kept, so nothing has silently
  failed to happen.
- **Undo of Unkeep when Keep is refused** (storage degraded): the row
  stays not kept, the snackbar closes, and the existing storage notice
  and refusal announcement apply.
- **Dismiss is session-only and changes no retention.**
  - The dismissed row is read and not kept, so its durable copy is already
    gone (`human-client-ui.md` §6). Dismiss removes it from what the view
    shows and from the session's memory once the snackbar closes.
  - It does not come back in this session. A restart would have
    removed it anyway.
  - A message that replies to a dismissed one shows the neutral
    unavailable-reply placeholder (§15), as for any message not held.
  - Dismiss is not offered while a Keep of the same message is still on
    its way to the store: dismissing it then would drop a message the
    person just asked to keep.
  - A dismissed message that gains a stored row while its snackbar is
    shown (a copy of it arrives; a Keep cannot be on its way, since
    Dismiss is not offered then) comes back in its place, and the Dismiss snackbar closes. The store now holds
    it, so leaving it out of the list would hide a kept or unread
    message (found in InterWeave#289's review, 2026-10-16). If the
    snackbar's Undo held focus, focus goes to the returned row's first
    control (§7).
- **Keep is refused because the copy is gone** (`CopyGone`: the
  message's stored copy was removed before the Keep reached the store).
  The row stays read and not kept, and it no longer offers Keep: the
  message can no longer be kept. No snackbar is shown, and the refusal
  is announced.
  If Keep was chosen from that row's menu, focus goes to the row's
  first remaining control; otherwise it stays where it was.
- **Keep is refused because storage is degraded.** The row stays kind
  A, no snackbar is shown, the existing storage notice and refusal
  announcement apply, and focus stays where it was.
- **Network denied.** Keep, Dismiss and Unkeep work. Retry is offered only
  if `actions` offers it, and its result is what the facade reports.
- **Leaving the conversation mid-swipe** cancels the swipe. Leaving it
  with a snackbar up closes the snackbar (§5).

## 9. Deliberately left out

- **Like, Accept, Reject.** Reactions and contact requests are features
  the app does not have. The owner sent them to architect-cto as a
  separate product question, and architect-cto answered on 2026-10-16:
  - **Reactions** are not in the product now. They would need their
    own record, as an explicit message the person sends, never a
    receipt sent on read. Until that record exists, no swipe or menu item
    sends one.
  - **Contact requests** are refused. A remote message may never ask
    for a trust change (`human-client-ui.md` §4, §8, §10).
- **Desktop.** The row's menu (§7) and the snackbar live in the shared
  views and appear on desktop, where the menu opens by keyboard or a
  secondary click. This spec is reviewed on Android only, except §6's
  wait, which the desktop needs most and is reviewed there too
  (acceptance 24).
- **The words.** language-culture finalised them (below).
  The keys below were added to `labels.rs` (rust-ui-dev's file) in
  InterWeave#289; those marked "existed" were there before. A swipe's
  revealed label is its menu item's text, so one key serves both. Two action names in this
  file are not the words the person sees: Retry reads "Send again"
  and Unkeep reads "Stop keeping". A message's action reads
  "Dismiss", because the message does not come back once its Undo
  closes (§8; the owner's ruling of 2026-10-16). A conversation's
  action stays "Hide", because a new message brings it back (§10).
  The prose of this file uses British spelling; the strings below are
  en-US, as all of `labels.rs` is.

  | where it is shown | text | `UiText` key |
  |---|---|---|
  | Keep menu item and swipe label | Keep | `Keep` (existed) |
  | message row: Dismiss menu item and swipe label | Dismiss | `Dismiss` |
  | conversation row: swipe label (§10) | Hide | `HideShort` |
  | Unkeep menu item and swipe label | Stop keeping | `Unkeep` (existed) |
  | Retry menu item and swipe label | Send again | `Retry` (existed) |
  | Cancel menu item and swipe label | Cancel | `Cancel` (existed) |
  | the conversation header's control (§10) | Hide conversation | `HideConversation` |
  | the snackbar's button | Undo | `Undo` |
  | snackbar and announcement after Keep | Kept | `ConfirmKept` |
  | snackbar and announcement after a message is dismissed | Dismissed | `ConfirmDismissed` |
  | snackbar and announcement after Unkeep | No longer kept | `ConfirmUnkept` |
  | snackbar and announcement after Cancel, `may_have_reached` false | Sending canceled | `ConfirmSendingCanceled` |
  | snackbar and announcement after Cancel, `may_have_reached` true | Sending canceled, may have reached the peer | `ConfirmSendingCanceledMayHaveReached` |
  | snackbar and announcement after a conversation hide | Conversation hidden | `ConfirmConversationHidden` |
  | announcement after any Undo | Action undone | `ActionUndone` |

  These are final. One more text is final from language-culture's pass
  of 2026-12-24; its key is still proposed.

  | where it is shown | text | `UiText` key (proposed) |
  |---|---|---|
  | snackbar without an action, and announcement, after a first Cancel the client refused because too many are waiting (§8) | Not canceled, still waiting to be sent. Too many other Cancels have not finished yet. Choose Cancel again after one of them has finished. | `CancelRefusedTooMany` |

  It must say that the message was not canceled, that it is still
  waiting to be sent, and that Cancel can be chosen again later. It
  names no peer and no message, so a channel's conversation uses it
  unchanged. It says "after one of them has finished" because a Cancel
  counts as waiting only until its answer, done or failed, reaches
  app-core's model side, and the model side then drops that Cancel
  from the count (`model_side.rs`, `Update::Done` and
  `Update::Failed`; read at 492a2c627). The app-core test
  `one_cancel_answered_at_the_limit_lets_the_next_one_go`, at
  65ce0daee on rust-ui-dev-01's branch (not yet on main), lets one
  of the waiting Cancels get its answer while their count is at the
  limit, and then checks that the refused row's next Cancel is sent
  and not refused. The text names no time, because only a stalled
  service reaches this case, and then no time is known. "Action undone", not "Restored": the Undo of Keep
  leaves a message not kept, and nothing is restored. The snackbar texts are new
  `UiText` keys even where a status label has the same words: a status
  label names a state, and a snackbar names what just happened.

  **A post to a channel** has no single peer, so the texts above and the
  status labels that say "the peer" are wrong for it
  (language-culture-en's REPLY 01a24dee). Each has a channel form,
  chosen by the kind of conversation the post belongs to, not by its
  status alone: `labels.rs` picks a status label from `OutboundStatus`
  alone today, so choosing by the kind of conversation needs a change
  to the build. The texts are
  language-culture-en's; the keys are proposals, and the build chooses
  the final ones.

  | where it is shown, in a channel's conversation | text | key (proposed) |
  |---|---|---|
  | snackbar and announcement after Cancel, `may_have_reached` true | Sending canceled, may have reached the channel | `UiText::ConfirmSendingCanceledMayHaveReachedChannel` |
  | a post's status label where `CancelledMayHaveBeenReceived` would show | Canceled, may have reached the channel | `LabelKey::CancelledMayHaveReachedChannel` |
  | a post's status label where `NeedsAttentionMayHaveBeenReceived` would show | May have reached the channel, send again or cancel | `LabelKey::NeedsAttentionMayHaveReachedChannel` |

  A direct conversation keeps the texts that say "the peer".

  **A waiting post** says "the peer" too: a post waiting to be sent
  shows its waiting status (`waiting_text`, chosen by status alone
  today) in place of its label, and four of the six texts a post can
  reach (below) name the peer.
  Each has a channel form, chosen by the kind of conversation as
  above. Which waits a post can reach is rust-ui-dev-02's reading of
  the code (REPLY 01a261ae, not observed in a run). A post waits as
  Sending or as Unconfirmed. Its last problem is none, Busy (the
  transport's own outgoing queues were full) or the runtime
  unavailable. Unavailable includes a session that lost its join of
  the channel. The Sending text for an unavailable runtime names no
  peer and stands. The Unconfirmed text for an unavailable runtime
  names the peer, and its channel form is one string for each host
  (in the table below). No-path
  and no-route come only from a direct send: a post with no member
  connected is published and stops waiting. "May have reached the
  channel" means the post may have been published to it, never that a
  member got it; the texts below say no more than that. Their words
  are language-culture-en's final English (REPLY 01a261b5).

  | the post's wait | text today | channel form | key (proposed) |
  |---|---|---|---|
  | Sending, no problem | Still sending, started {age} | stands: it names no peer | — |
  | Sending, Busy | Still sending, started {age}. Last attempt: the network or the peer was busy | Still sending, started {age}. Last attempt: the network was busy | `UiText::WaitingSendingBusyChannel` |
  | Sending, runtime unavailable | daemon host: Still sending, started {age}. Last attempt: the transport daemon was not available; embedded host: Still sending, started {age}. Last attempt: the network service was not available | stands | `HostText::WaitingSendingUnavailable`, unchanged |
  | Unconfirmed, no problem | May have reached the peer. Still sending, started {age} | May have reached the channel. Still sending, started {age} | `UiText::WaitingMaybeChannel` |
  | Unconfirmed, Busy | May have reached the peer. Still sending, started {age}. Last attempt: the network or the peer was busy | May have reached the channel. Still sending, started {age}. Last attempt: the network was busy | `UiText::WaitingMaybeBusyChannel` |
  | Unconfirmed, runtime unavailable | daemon host: May have reached the peer. Still sending, started {age}. Last attempt: the transport daemon was not available; embedded host: May have reached the peer. Still sending, started {age}. Last attempt: the network service was not available | daemon host: May have reached the channel. Still sending, started {age}. Last attempt: the transport daemon was not available; embedded host: May have reached the channel. Still sending, started {age}. Last attempt: the network service was not available | `HostText::WaitingMaybeUnavailableChannel`, both hosts |

  A post must never show "the peer". If the build ever hands a post
  the no-path or no-route problem, the post shows the channel form of
  its status with no problem: Still sending, started {age} when it is
  Sending, or the Unconfirmed form when it is Unconfirmed. The clause
  that names the peer is dropped. A direct conversation keeps
  every waiting text as it is.
- **A snackbar held past 2 minutes, and a setting for its time.** §6's
  wait ends at 2 minutes, the longest Android's own setting offers, so
  a snackbar never lingers on a screen the person left in mind long
  ago. A person who needs longer loses the snackbar's Undo; a
  setting in the app that turns the timeout off or lengthens it would
  remove that, and is a new capability, so it is architect-cto's to
  decide, not this spec's. Reading a desktop system's own notification
  or accessibility timeout, as Android's is read, is not specified: the
  desktop build reads none today, and the wait does not depend on one. A key that undoes the last action from
  anywhere (Ctrl+Z) is left out too: the composer's field already
  gives it a meaning.
- **The colour values and icon shapes.** rust-ui-dev chooses them,
  against the roles and contrasts named in §7, until a brand-comms
  holder is placed here.

## 10. Swipe on a conversation row (Chats list)

The owner's ruling, 2026-10-16: "Left = hide the conversation for now,
offered only when it holds nothing unread, pending or kept, with a
snackbar Undo; right = nothing."

- **Offered** only when every message in the conversation is a read,
  unkept inbound message (kind A) or an accepted outbound one (kind D).
  If any row is unread, kept or pending, the row does not move either
  way. A right swipe never moves the row.
- **A received card proposal in the conversation** (contact-cards
  §5.4, a row of kind E there) follows the owner's ruling as a message
  does. While it is unread it is unread content (contact-cards
  §5.4.5), so Hide is not offered. Once it has been read, and is still
  neither accepted nor declined, it is none of what the ruling names
  (unread, pending or kept). The read proposal is then treated as a
  read message of kind A: it does not stop Hide, and the "Offered" rule
  above decides by the conversation's other rows. When the read
  proposal is the conversation's only row, whether the conversation
  never held a message or every message in it has been dismissed, Hide
  is offered: the conversation then holds nothing unread, pending or
  kept, which is all the owner's ruling asks. On commit the
  proposal leaves the list with the messages. The proposal leaves the
  session as the messages do, when the snackbar closes. The proposal
  is not declined: nothing is sent, and nothing is written to the
  store, because its durable copy was removed when it was read
  (`RETENTION.md`). Undo brings the proposal back in its place in the
  conversation. After the snackbar has closed, a new message into the
  hidden conversation brings back only that message, never the
  proposal. This answers rust-ui-dev-01's question of 2026-12-14
  (REPLY 01a2751d-1574). Hypothesis, not tested with people: a person
  who hides a conversation after its proposal was shown has seen the
  card, and expects the proposal to go with the conversation, as the
  conversation's read messages do. A person who wants the card accepts
  the proposal first.
- **Never offered on the row of a joined or configured channel**, as
  channel-join-leave §5.3 defines those channels, whether or not its
  posts are read. Channel-join-leave §5.3's rule (2026-12-13) narrows
  the "Offered" rule above for such a row, and gives the reasons. For
  every other row the owner's ruling is unchanged.
- **Gesture** as §4: the same slop, angle rule, threshold, fling, haptic
  tick and edge-inset rule. The revealed label reads "Hide", beside
  Dismiss's icon.
- **On commit** the conversation leaves the list and the space closes,
  drawn as §5 says (how a row that leaves is drawn).
  Its messages are dropped from the session as Dismiss drops one
  (§8): nothing is written to the store, and none of them can be kept
  any more. The snackbar reads "Conversation hidden", with Undo.
- **Undo** puts the conversation back in its place with its messages.
- **A new message** into a hidden conversation brings it back to the
  list, holding only that message.
- **A new message while the hide's snackbar is still up.** The
  arrival wins, and nothing is lost: the conversation comes back in its
  place with all its messages and the new one, as an Undo would bring
  it. The snackbar closes, and the arrival is announced as any new
  message is. A new message is a reason to see the conversation, and
  merging a later Undo into a list that already holds the new message
  would risk a duplicate row. If the snackbar's Undo held focus, focus
  goes to the returned conversation's row (§7). Otherwise it stays where
  it was.
- **Equivalent without the gesture.** The conversation's own screen has
  a "Hide conversation" control in its header, shown only when the
  conversation is offered. It returns to the list and shows the same
  snackbar there. The Chats row itself gains no button. TalkBack users
  reach the control by opening the conversation. Opening it reads its
  unread rows, but a conversation offered for hiding has none.
- **Focus** moves after a hide only if it was inside the conversation's
  row, as for a message (§7). It goes to the next conversation row, or
  the previous one if it was the last, or the Chats screen's
  "Conversations" heading (§7) if the hidden conversation was the only
  row. A touch that swiped the row does not by itself move focus: focus
  moves only when it is inside that row as the row leaves. When focus
  is anywhere else, it stays where it was. After Undo, it goes to the
  restored row.
- **Focus after the header's "Hide conversation"**, which returns to
  the list (the way a TalkBack user hides a conversation): focus goes
  as after a swipe, to the next conversation row, else the previous
  one, else the Chats screen's "Conversations" heading. It never goes
  to the top of the list, and is never lost.
- Announced as §7, with the snackbar's words.

## 11. Acceptance — what a reviewer checks on a device

Run on an Android phone or emulator with a debug build, once with
TalkBack off and once with it on, and once with "Remove animations" on.

**Precondition for every TalkBack check** (the TalkBack run, item 12,
item 17's TalkBack sentence and every TalkBack row of item 21):
TalkBack reaches the app's controls. On main 761d72b3 it cannot:
Slint 1.18.1's Android backend carries no accessibility bridge, so the
window is one View with no children. The bridge is rust-ui-dev's to
build; how to build it is architect-cto's decision, on rust-ui-dev's
measurement (2026-10-16). Until it lands, those checks are blocked, not
passed.

1. On a kind-A row:
   - a slow drag right past 40 % of its width shows the Keep icon and
     label, changes the fill and ticks once;
   - releasing makes the row read Kept, with a "Kept" snackbar;
   - Undo makes it unkept again.
2. On a kind-A row, a drag right to 30 % and back gives no tick on the
   way back and nothing on release. Releasing a drag at 30 % also does
   nothing.
3. A fling right of about 75 dp from touch-down, taking about 150 ms,
   on a kind-A row commits Keep.
4. On a kind-A row:
   - a drag left past the threshold dismisses it and shows "Dismissed";
   - Undo puts it back in the same place;
   - without Undo, after the snackbar closes, it does not come back in
     this session.
5. On a kind-B row:
   - a drag right does not move the row;
   - a drag left commits and shows "No longer kept";
   - Undo within the timeout makes it kept again. Check by restarting
     the app: the message is still there.
6. On a kind-B row, a drag left followed by killing the app from Recents
   before the snackbar closes: after restart the message is gone, as
   "No longer kept" said.
7. On a kind-B row, a drag left, then Undo, then killing the app: after
   restart the message is still kept.
8. On a kind-C row (no daemon or network, so it stays pending):
   - a drag right retries it and shows no snackbar. Its status is what
     the facade reports, shown as its waiting status: "Still sending,
     started {age}" while Sending, or "May have reached the peer. Still
     sending, started {age}" while Unconfirmed, for a row an earlier
     attempt may have reached (`may_have_reached`, §5: for example after
     a timeout, or after the peer was unreachable). Either text may add
     the last attempt's problem. A post in a channel's conversation
     shows the channel form of its waiting status instead (the bullet
     on a post waiting to be sent, below). The status is the same as
     after Retry from the menu. Within one app session, a row whose only
     failures leave `may_have_reached` false (an unknown peer, for
     example) has a status beginning "Still sending". After a restart,
     a row with any earlier attempt has a status beginning "May have
     reached the peer. Still sending", or "May have reached the
     channel. Still sending" when the row is a post in a channel's
     conversation, because the outcome of an attempt made before the
     restart is not known (`may_have_reached` is rebuilt as
     `attempts > 0` for every pending row the client
     reloads: `crates/human/transport-client/src/client.rs`, agreed
     amendment A1b; the transport-client README states it under
     `Cancelled`, and RETENTION.md §2 for an undone cancel). Items 5, 6
     and 7 restart the app before this item, and item 9 after it, so
     check the Sending case on a kind-C row created after item 7's
     restart;
   - a drag left removes it and shows "Sending canceled";
   - Undo restores it in place, pending, with the same app message id
     and transport message id (the diagnostics view shows both).
   - with a reachable peer and an attempt held in flight (a test build
     or a slowed link), a drag left shows "Sending canceled, may have
     reached the peer". If no device run can hold an attempt in flight,
     two tests show it instead. The transport-client test that cancels
     a row while its attempt is held in flight shows that the cancel is
     reported as a cancel that may have reached the peer
     (`a_row_cancelled_on_the_wire_is_cancelled_as_may_have_reached`,
     in `crates/human/transport-client/tests/flights.rs`),
     and the ui-slint test of the snackbar's text shows the words
     (`a_cancels_snackbar_says_whether_it_may_have_reached_the_peer`).
   - the same on a post in a channel's conversation shows "Sending
     canceled, may have reached the channel", never "the peer" (§9, a
     post to a channel). If no device run can hold the attempt, the
     ui-slint tests of the snackbar's text show it. The row is gone
     at once, so no status label shows in this run: the ui-model tests
     of the status label show that a channel post's cancelled and
     needs-attention labels with `may_have_reached` true are the
     channel forms of §9, and that a direct conversation's labels are
     the peer forms.
   - a post waiting to be sent shows the channel form of its waiting
     status (§9, a waiting post), never "the peer". No device run can
     hold a post in each wait, so the ui-model tests of `waiting_text`
     show it. Each of the six waits a post can reach gives the table's
     text for a channel post. A post handed the no-path or no-route
     problem gives the form with no problem. The same ten
     (status, problem) pairs in a direct conversation give the peer
     texts. Because the text is chosen where the row is drawn, a
     ui-slint test also shows that a channel post's drawn status and
     announced status are both the channel form, and that for a message
     in a direct conversation both are the peer form.
9. On a kind-C row, a drag left followed by killing the app before the
   snackbar closes: after restart the message is not pending, and this
   client never sends it again, even once a network is available.
10. On a kind-D row, neither direction moves the row.
11. A vertical scroll that starts on any row, drifting sideways less
    than it moves vertically, scrolls and never swipes. That includes
    a drag 55–60° off horizontal, which Slint's own swipe handler
    would take.
12. With TalkBack on (under the precondition above):
    - every action in 1–9 can be done from the row's menu alone,
      opened by the bubble's default action;
    - each result is announced;
    - every focus case in item 21 marked "TalkBack" lands where the
      table says.
13. Every menu item and the snackbar's Undo measure at least 48 × 48 dp
    (the Accessibility Scanner). It reads the accessibility tree, so this
    item is under the precondition above. Layout Inspector cannot
    measure the targets: it reads the View hierarchy, and the Slint
    window is one View, with or without a bridge.
    Until it holds, the ui-slint view tests check each target's size, and
    a screenshot shows the drawn size.
14. With "Remove animations" on, the row still follows the finger, but
    spring-back and space-closing are instant.
15. A swipe started at a screen edge, inside the back-gesture zone,
    performs the system back gesture and does not move the row.
16. In an RTL locale (Settings › Developer options › Force RTL layout
    direction, or an RTL language), a swipe to the left on a kind-A row
    commits Keep, and a swipe to the right dismisses it.
17. On the Chats list, a conversation holding only read messages that
    are not kept and sent messages accepted by the remote transport:
    - a drag left hides it and shows "Conversation hidden";
    - Undo puts it back;
    - a drag right does not move it.

    A conversation holding an unread, kept or pending message moves in
    neither direction. The row of a joined or configured channel does
    not move either, whether or not its posts are read (§10;
    channel-join-leave acceptance 2b checks it). On the conversation's
    screen, the "Hide conversation" control does the same as the swipe
    and is shown only when the swipe is offered.

    A direct conversation that holds a received card proposal, neither
    accepted nor declined, and otherwise only read messages that are
    not kept (§10): while the proposal has not been shown (its card
    arrived while the conversation was not open), the row moves in
    neither direction. Once the conversation has been opened and the
    proposal shown, and so read, a drag left hides the conversation.
    Undo brings the conversation back with its messages and the
    proposal in their places. After the Undo, the conversation is
    hidden a second time, and no Undo is pressed before that snackbar
    closes. A new message from that peer then brings the conversation
    back, holding only that message. When the person opens the
    conversation, it shows no proposal. A conversation whose read
    proposal is its only row is hidden by a drag left in the same way.
    That hide is checked twice, once for each way that state comes about:
    in a conversation whose messages have all been dismissed, and in
    one that has never held a message and holds only the proposal.
    Neither of the two hides is built on main c0b4fc3c3, which refuses
    the hide in both ways (rust-ui-dev-01, REPLY 01a2cb98), so on that
    commit both checks read "not hidden". The ui-model tests of the two
    hides,
    `a_read_proposal_alone_offers_a_conversation_its_hide` (caf22f0cf)
    and
    `a_read_proposal_left_alone_after_every_message_was_hidden_offers_the_hide`
    (47d2bd229), are on rust-ui-dev-01's branch (not yet on main).

    With TalkBack on (under the precondition above), "Conversation
    hidden" is announced and Undo is reachable. Where focus lands is
    item 21.
18. The ui-model tests show:
    - which swipes are offered is computed from `actions` and the
      Dismiss rule, for kinds A–D, and for a conversation from §10's rule,
      including that Dismiss is not offered while a Keep of the same
      message is on its way;
    - Unkeep and Cancel raise their intent at commit, not when the
      snackbar closes;
    - the Undo of Keep raises Unkeep, the Undo of Unkeep raises Keep
      with the released row as `from`, and the Undo of Cancel restores
      the cancelled record with its ids, destination, media type,
      stored bytes and attempt count unchanged;
    - the Undo of Dismiss raises nothing.
19. While a Cancel waits for the facade's answer (a slowed store in the
    app-core tests, or on a device if a test build can slow it),
    dismissing another row keeps the "Dismissed" snackbar and its Undo.
    The Cancel's success, arriving while that snackbar is shown, is
    announced and shows no snackbar. When the "Dismissed" snackbar has
    already closed before the success arrives, the Cancel's own snackbar
    shows, with its Undo. The same holds for a channel's "Leave failed"
    snackbar with its Try again (channel-join-leave §7.3). In the
    ui-model tests, with a channel post's Cancel issued and its answer
    not yet given, a Leave that fails opens that snackbar. The Cancel's
    success, arriving while that snackbar is shown, leaves it shown
    with its Try again, is announced, and shows no snackbar. When the
    "Leave failed" snackbar has already closed before the success
    arrives, the Cancel's own snackbar shows, with its Undo. The ui-model
    test
    `a_cancels_success_leaves_a_newer_leave_failed_snackbar_its_try_again`,
    at 45301e1fe on rust-ui-dev-01's branch (not yet on main), checks
    both "Leave failed" cases: the snackbar still shown when the success
    arrives, and the snackbar closed before the success arrives. The
    build before that test, at 65ce0daee, replaced the "Leave failed"
    snackbar, while it was still shown, with the Cancel's own. In the
    ui-slint view tests, which delay the Cancel's answer (as the tests
    of item 24 do), a Cancel swiped by
    touch slides the row out, and its space stays open: the rows below
    do not move. With no answer, the row starts to spring back between
    1.5 s and 2 s after the commit (§8). It is drawn in the state the
    facade reports, with no mark, and nothing is announced. The success
    that follows closes the space, and the Cancel's success is
    announced. In a second run, the success arrives within the 1.5 s:
    the space closes at the success, and the row does not spring back
    first. In a third run, Dismiss is chosen from another row's menu
    before the Cancel's answer comes. The Cancel's row springs back at
    once, before 1.5 s. (The view test
    `another_rows_dismiss_springs_a_waiting_cancels_row_back_at_once`,
    in `crates/human/ui-slint/tests/snack_wait.rs`, checks this. It is
    commit 508eb7c69 on rust-ui-dev-01's branch and is not on main yet.)
    In the app-core tests, with the first Cancel's answer held back:
    - a second Cancel of the same row sends nothing more, and shows no
      snackbar, announcement or result of its own. The first Cancel's
      success then shows its one snackbar, with its Undo (§8, "A
      second Cancel while the first waits");
    - a Retry of that row is sent. The Cancel is answered first and
      shows its snackbar, and the Retry shows nothing (§8, "Retry
      while a Cancel of the same row waits").
    `a_second_cancel_while_the_first_waits_sends_nothing_and_shows_nothing`
    and `a_retry_while_a_cancel_waits_is_sent_and_finds_the_row_cancelled`,
    in `crates/human/app-core/tests/root.rs`, check these two. They are
    in commit 508eb7c69 too, and are not on main yet. Not checked yet:
    what a second Cancel by touch swipe looks like (the row slides out
    and holds again), which needs a view test or a device run.
20. With a store that refuses writes (in the app-core or ui-model tests,
    and on a device if a test build can make storage refuse):
    - a Cancel the store refuses shows no snackbar, and the storage notice shows.
      In the ui-slint view tests, with the Cancel refused, its row
      springs back, or is already at rest, in the state the facade
      reports, and its space never closed;
    - a refused Unkeep leaves the row kept, with no snackbar, and the
      storage notice shows;
    - a refused Undo of Keep leaves the row kept and closes the
      snackbar;
    - a refused Undo of Cancel leaves the row cancelled and sends
      nothing.
21. **Focus, every case.** "Keyboard" means focus placed with a hardware
    keyboard or `adb shell input keyevent` (Tab, arrows) and read from
    the drawn focus indicator in a screenshot. A case that ends with a
    touch, such as a touch swipe, leaves no indicator to read: a touch
    hides the focus ring, so no ring is drawn after it
    (`design/2026-10-16-android-look.md` §7, Android review F5). The
    touch itself does not move keyboard focus, and the ring shows again
    at the next Tab. The keyboard check of such a case is one Tab after
    the case's result shows (for a Cancel, after the snackbar of the
    successful Cancel shows), and the ring then shows on the next
    control in Tab order after the one named in the "focus goes to"
    column. A result about scrolling is read before that Tab, because
    the Tab scrolls the view to the newly focused control.
    `uiautomator dump` cannot read keyboard focus: on main 761d72b3 the Android build exposes the
    Slint window as one `View` with no children, and nothing in the
    repository bridges Slint's accessibility tree to Android's (seen on
    the Pixel 9a, 2026-10-16). Once the bridge that item 12 needs exists,
    `focused="true"` in the dump is the stronger check. "TalkBack"
    means the same
    with TalkBack's focus, a person's check (item 12). "Tests" means the
    ui-model or app-core tests, with a store that refuses writes where
    the case is a refusal. "The ui-slint view tests" means the tests of
    the built Slint view in `crates/human/ui-slint/tests/`. They read
    the focused control from the view itself, with no device. "With a
    slowed store" means that the ui-slint view tests delay the Cancel's
    answer, as item 19 says.

    | case | focus goes to | checked by |
    |---|---|---|
    | Dismiss or Cancel from the menu, focus in the row (for Cancel, when it succeeds) | next row's first control | keyboard, TalkBack |
    | the same, and the row was the last in the list | previous row's first control | keyboard, TalkBack |
    | the same, and it was the conversation's only row | the conversation's header title; the keyboard does not open | keyboard, TalkBack |
    | a touch swipe Dismiss or Cancel, TalkBack off, focus elsewhere (for Cancel, when it succeeds) | stays where it was; the list does not scroll | keyboard (focus a control in another row first) |
    | a touch swipe on the row that holds keyboard focus (for Cancel, when it succeeds) | as the three menu rows above | keyboard |
    | a swipe with TalkBack on | cannot occur: TalkBack takes one-finger swipes, so the person uses the menu | — |
    | Cancel from the menu, until its answer | that row's first control | the ui-slint view tests with a slowed store |
    | a touch swipe Cancel, focus inside that row, until its answer | stays where it was, in the row slid out or sprung back | the ui-slint view tests with a slowed store |
    | Undo of Dismiss or Cancel | the restored row's first control | keyboard, TalkBack |
    | Keep or Unkeep from the menu | that row's first control | keyboard, TalkBack |
    | Keep or Unkeep by a touch swipe, focus inside that row | that row's first control | keyboard |
    | Keep or Unkeep by a touch swipe, focus elsewhere | stays where it was | keyboard |
    | Retry by swipe | stays where it was | keyboard |
    | Retry from the menu | that row's first control | keyboard |
    | Show source from the menu, and when the source closes | that row's first control | keyboard, TalkBack |
    | the menu opened, then closed by Escape, Back or a tap outside | that row's first control | keyboard, TalkBack |
    | a pending row becomes accepted while its menu is open | the menu closes; that row's first remaining control (its bubble) | tests |
    | Undo of Keep or Unkeep | that row's first control | keyboard, TalkBack |
    | Keep refused (storage degraded) | stays where it was | tests |
    | Keep refused because the copy is gone (`CopyGone`), Keep chosen from that row's menu | that row's first remaining control | tests |
    | the same, focus elsewhere | stays where it was | tests |
    | Cancel refused | by swipe, stays where it was; from the menu, that row's first control: the row never left | tests |
    | a first Cancel refused because too many are waiting (§8) | by swipe, stays where it was; from the menu, that row's first control; the refusal's snackbar takes no focus | tests; the ui-slint view tests (item 25); the focus target from the menu, checked by `a_cancel_refused_for_too_many_from_the_menu_leaves_the_row_and_shows_the_snackbar`, at 0ae54de74 on rust-ui-dev-01's branch (not yet on main) |
    | Cancel refused after the person left the conversation | stays where it is; the refusal is only announced | tests |
    | Cancel succeeds after the person left the conversation | stays where it is; the success is only announced | the ui-slint view tests with a slowed store |
    | a Cancel, from the menu or by a touch swipe, and focus moved out of or into the row before the success | as §7 judges it when the row leaves: the next row's first control (else the previous, else the header title) if focus is in the row then, else it stays where it is | the ui-slint view tests with a slowed store |
    | Unkeep refused | stays where it was | tests |
    | Undo of Keep refused | that row's first control | tests |
    | Undo of Unkeep refused | that row's first control | tests |
    | Undo of Cancel refused | next row's first control, else the previous, else the conversation's header title | tests |
    | Undo of Dismiss refused | cannot occur: it writes nothing | — |
    | Chats: hide by swipe, focus in the conversation's row | next conversation row | keyboard |
    | Chats: the same, the row was the last | previous conversation row | keyboard |
    | Chats: the same, it was the only row | the "Conversations" heading | keyboard |
    | Chats: a touch swipe hide, focus elsewhere | stays where it was | keyboard |
    | Chats: "Hide conversation" in the conversation's header | the hidden row's place: next row, else previous, else the "Conversations" heading | keyboard, TalkBack |
    | Chats: Undo of a hide | the restored conversation row | keyboard, TalkBack |
    | Chats: a new message restores a hidden conversation (§10), focus on the hide's Undo | the returned conversation row | tests |
    | Chats: the same, focus elsewhere | stays where it was | keyboard |
    | a dismissed message gains a stored row (§8), focus on the Dismiss's Undo | the returned row's first control | tests |
    | the same, focus elsewhere | stays where it was | tests |
    | the snackbar reaches its 2 minutes (§6), focus on its Undo | the first control of the action's row, or, for a removed row, as after a removal (§7) | keyboard |
    | the snackbar is swiped away or replaced, focus on its Undo | as at its 2 minutes | keyboard |
    | any case above whose target is scrolled off screen (an Undo's restored row, the snackbar closing) | that target, scrolled into view | keyboard; the ui-slint view tests |
    | leaving the conversation with focus on the snackbar's Undo | the conversation's row on the Chats list, else the "Conversations" heading (look spec §5, "Back to Chats") | keyboard |
    | the app goes to the background with focus on the snackbar's Undo, then returns | as at its 2 minutes | keyboard |
    | Chats: a swipe with TalkBack on | cannot occur, as above | — |

    The two headings take focus (§7), and every case where the focused
    control goes names a target, so focus is never lost.
22. **The focus indicator.** Tab through a conversation (every row
    kind, a row with a link, the snackbar's Undo, the header title) and
    the Chats list (each row, the "Conversations" heading): every stop
    draws the ring of §7, and the ring measures 3:1 or more against what
    it sits on, from a screenshot, in the dark and the light scheme.
23. **The row's menu** (§7), on the Pixel 9a, and the desktop where
    named:
    - at rest, nothing shows under any bubble of any row kind: no
      button, no action label;
    - a long-press held within the slop opens the menu with one haptic
      tick, and the bubble shows its pressed state layer while it is
      open; a press that passes the slop before the long-press time
      opens nothing, and a long-press on a link opens the menu and not
      the link;
    - with a hardware keyboard, Enter, the Menu key and Shift+F10 on a
      focused bubble each open it, with focus on its first item;
    - its items are, in order: kind A Keep, Dismiss; kind B Unkeep;
      kind C Retry, Cancel; and Show source last on every kind;
    - a drag that starts on an open menu's item moves no row and
      commits nothing; a tap outside closes the menu and does nothing
      to the row under it;
    - after a long-press opens the menu, lifting the same finger
      chooses nothing and the menu stays open; sliding it onto an
      item and lifting there chooses that item; sliding it sideways
      past the swipe threshold moves no row and commits nothing;
    - on the desktop, a secondary click on a bubble opens the same
      menu.
24. **The snackbar's wait** (§6), on the desktop, by keyboard and by
    the ui-slint view tests, in a conversation of at least ten rows,
    with Dismiss chosen from the third row's menu by keyboard:
    - with focus left where the Dismiss put it, the snackbar is still
      shown 10 s later, and 2 minutes after it appeared it closes, and
      focus stays on that row;
    - Tab from there to the Undo, taking longer than 6 s, then Enter:
      the message is back, as Undo always restores it;
    - Tab on from the Undo to the composer's field (in a channel that
      was left, to the line that stands in its place): the snackbar
      closes 6 s later;
    - Shift+Tab above the row focus landed on: the snackbar closes 6 s
      later; and Tab back into the span before those 6 s end keeps it
      shown, the 6 s starting again in full when focus next leaves;
    - with the pointer resting on the snackbar and focus outside the
      span, it stays shown past 6 s and closes 6 s after the pointer
      leaves; with the pointer still on it, it closes at 2 minutes;
    - another window raised over the app, focus still in the span
      inside it, does not start the 6 s;
    - with two identities held, both on, the added one the default: on
      the first identity's page, Turn off; while `ConfirmIdentityOff`
      shows, Turn on with its answer held (contact-cards §5.2, "While a
      change runs"), and Shift+Tab from the overflow button, where
      focus stays (contact-cards §9, item 1), to the Undo, shown
      disabled: the snackbar is still shown 10 s later, as with focus
      on an enabled Undo;
    - the same on a contact's page (Remove photo), a channel's "Leave
      failed" snackbar (focus on Try again), and Peers (Remove): each
      waits while focus is between where its action left focus and its
      action;
    - an anchor after the action, with two identities held, both on,
      the added one the default: on the first identity's page, Turn off
      chosen from the overflow by keyboard, focus staying on the
      overflow button (contact-cards §9, item 1), which Tab reaches
      after the Undo (identities §11): the snackbar is still shown 10 s
      later; Shift+Tab to the Undo, then 10 s more: still shown; Tab
      from the Undo to the overflow button again, then Tab on to the
      next control that Tab reaches, outside the span: it closes 6 s
      later. In a second
      run, after the same Turn off, Shift+Tab to the Undo, then
      Shift+Tab again to the control before it: it closes 6 s later;
    - a menu takes its opener's place: on the identity's page, after
      the same Turn off, Enter on the overflow button opens its menu
      with focus on its first item, and the snackbar is still shown
      10 s later; Escape puts focus back on the button, and it is still
      shown. In the ten-row conversation, after the Dismiss, Shift+Tab
      up to the app bar's overflow button and Enter: with its menu
      open, the snackbar closes 6 s after focus first left the span;
    - an anchor that leaves the page, by the ui-slint view tests, which
      delay the Cancel's answer (and on a device where a test build can
      slow the store, as item 19 says). In the ten-row conversation, the
      row after the third is a pending one whose message contains a
      link. The view test cancels that row as an Android touch swipe
      would. While the Cancel waits, Dismiss from the third row's menu
      puts focus on the pending row (§7), and the "Dismissed" snackbar
      is the one under test, its anchor the pending row. Then each run
      puts focus in its own place, given below, and the Cancel succeeds.
      Its success is announced, the "Dismissed" snackbar stays (§6's
      first bullet), and the pending row leaves. With focus on the
      composer, the snackbar closes 6 s after focus reached the
      composer: the row's leaving neither restarts nor stops the time.
      With focus on a row further down, the snackbar is still shown 10 s
      after the success. With focus on the pending row's link, focus
      stays on the link until the success, then goes to the next row
      (§7), and the snackbar is still shown 10 s later. An anchor that
      comes back (§6) has no flow to drive, since a refused Cancel never
      removes its row (§8). A ui-slint unit test, to be written with the
      build (rust-ui-dev-01's, on #909), checks the rule instead. Its
      setup is a snackbar's span whose anchor is removed and then
      restored at the same place while the snackbar shows. Its result is
      that the restored control is the anchor again: with focus on it,
      the time does not run. No view test or device run checks it;
    - a scrolled-out anchor has not left: on the desktop, after the
      Dismiss, the mouse wheel scrolls the row that focus landed on
      out of view. After 10 s, the snackbar is still shown, the list
      has not been scrolled back by the app, and focus is still on
      that row (its focus ring is drawn when it is scrolled back into
      view);
    - on Android, with the accessibility timeout at its default and a
      hardware keyboard, Tab to the composer, then
      swipe Keep on a row above it by touch: focus stays in the
      composer, and the snackbar is still shown 10 s later. Where the
      check needs the screen reader's focus, it is blocked until the
      app has an accessibility tree on Android (the release gate), not
      passed.
25. **A first Cancel refused because too many are waiting** (§8). The
    case needs the limit's count of Cancels unanswered, so it is
    checked where answers can be held back:
    - in the app-core tests, with every Cancel's answer held back
      and the limit reached (as `cancels_in_flight_stay_within_what_can_be_held`
      reaches it): a Cancel of another row sends nothing, the row stays
      pending, and the outcome carries `CancelRefusedTooMany` as a
      snackbar without an action and as a polite announcement. With a
      "Dismissed" snackbar shown first, that snackbar stays with its
      Undo and the refusal is only announced; with a channel's "Leave
      failed" snackbar shown first (channel-join-leave §7.3), that
      snackbar stays with its Try again and the refusal is only
      announced. The app-core test
      `a_cancel_refused_for_too_many_leaves_leave_failed_its_try_again`,
      at cef710365 on rust-ui-dev-01's branch (not yet on main), checks
      the "Leave failed" case. Another row's first Cancel, at the limit,
      gives the refusal again. A second Cancel of a row whose own
      Cancel is waiting, at the limit, sends nothing and shows nothing. With
      the refusal's snackbar shown, the success of a Cancel sent before
      the refused one shows that Cancel's snackbar, with its Undo, in
      place of the refusal's. The app-core test
      `a_cancels_success_replaces_the_refusals_snackbar_with_its_undo`
      and the ui-model test
      `a_cancels_success_replaces_a_newer_snackbar_without_an_action`,
      both at 65ce0daee on rust-ui-dev-01's branch (not yet on main),
      check this last case; the build at 884f3e61f only announced that
      success;
    - in the ui-slint view tests, with the same held answers: a Cancel
      swiped by touch slides the row out and springs it back at once,
      well before 1.5 s; the refusal's snackbar shows with no action
      and has not closed before 10 s have passed (checked just before
      10 s); while the pointer stays on it, it stays past its time and
      closes at 2 minutes; focus stays where it was. The same
      Cancel from the row's menu leaves the row unchanged, puts focus on
      the row's first control, and shows the same snackbar. The view
      test
      `a_cancel_refused_for_too_many_from_the_menu_leaves_the_row_and_shows_the_snackbar`,
      at 0ae54de74 on rust-ui-dev-01's branch (not yet on main),
      checks that focus is then on the row's bubble, its first
      control; at 884f3e61f it checked only that the refusal left
      focus where it was once the menu had closed;
    - on a device or the desktop window: blocked, not passed, until a
      test build can hold back the service's answers to Cancels. No
      test hook holds back those answers (found by rust-ui-dev-01,
      2026-12-24): the service answers each Cancel in the same step in
      which it receives the Cancel, and the send-hold hook
      (`INTERWEAVE_TEST_SEND_HOLD_FILE`) holds back sends, not Cancels.
      A hook that holds back a Cancel's answer would be a new app-core
      test hook, and none has been asked for;
    - the announcement as a screen reader speaks it: blocked on Android
      until the app has an accessibility tree (the release gate); on the
      desktop, blocked with the window check above.
