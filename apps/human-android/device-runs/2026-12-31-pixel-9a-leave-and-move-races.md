# Pixel 9a device run, 2026-12-31: the Leave and Move race hooks

The first run of the debug APK's adb hooks for the channel Leave
dialog and for Move: channel join and leave acceptance 9d and 9e
(`design/2026-12-03-channel-join-leave.md`), and identities F33 with
acceptance 21 (`design/2026-11-04-identities.md`). Every time below is
UTC, except the APK's `lastUpdateTime`, which is phone time. The
phone's log prints its own zone (UTC+1), and the times read from it
are converted.

## The phone and the build

- **Pixel 9a** at 192.168.1.141:35091, reached through
  `.agent-fabric/bin/phone-run` under the `pixel-9a` lease, 03:43Z to
  04:18Z, on architect-cto's slot (REPLY 01a2ca30-7c8b, on the terms of
  01a2c898-3c9f and 01a2c8c8-b83e).
- **InterWeave**: rust-ui-dev-01's debug APK of `2de113446`
  (`versionName` 0.5.0, `lastUpdateTime` 2026-12-30 13:56:25 phone
  time), an ancestor of #979's head `388e34086`. Between `2de113446` and
  main `fb5f31583` the tree differs in `Cargo.lock`, `deny.toml`, docs,
  design notes, `tools/ci` and `tools/host/android`, and in no app
  code. Nothing was installed.
- **Start state**, read before the first run: the APK above;
  Conversations empty under the "cannot reach anyone" banner; per-app
  language none; `zen_mode` 0. The endpoint the service speaks as,
  `12D3KooWKz4E…Vjds9`, is from the app's log (`admin.trust.seed
  endpoint=`). Your identities and Peers were not opened. Contacts was
  first opened only after the F33 contacts were seeded (below), so the
  run does not show whether any contact was there before it.
- **Every input was injected**: `input tap` on coordinates from a
  screenshot, `input keyevent` 61/66/4 (Tab, Enter, Back) and
  `input keycombination 59 61` (Shift+Tab). The Pixel has no hardware
  keyboard, so F33's keyboard runs are adb key events, not a person's
  keyboard. The script's helpers for `input tap`, `input keyevent` and
  `input text` checked that InterWeave held the top window before each
  input. The Shift+Tab `input keycombination` was sent without a
  helper, so the top window was not checked before it. Do Not Disturb
  was not changed (the slot's terms allow no change to a setting).

Each hook's own log line (logcat, tag `interweave`, `race hook: `,
`send hook: `, `contacts hook: `) is quoted below as the hook printed it.

## Channel join and leave, 9d

All posts went under the first identity to channels named
`j289-leave-<n>`, which no peer has joined, and each run left its
channel.

- **First run** (`j289-leave-1`), 03:44Z to 03:48Z: `HOLD_SENDS` with the
  service running, "send hook: pending posts are held"; one post written;
  `LEAVE_RACE` `post`, "race hook: the next Leave dialog's counts race
  post"; Leave channel. The dialog said "1 post to this channel is still
  waiting to be sent", with the race's post already drawn behind it.
  Leave: "Could not leave #j289-leave-1, because the posts waiting to be
  sent are no longer what you were shown. Nothing was changed."
  (`LeaveFailedMorePending`), with focus on `more-options`, the overflow
  button, as the trace named it (no Tab press checked it); both posts
  still showed "Still sending".
  Try again: the dialog said 2 posts. **Passed, except for one check**,
  which was not run: the focus on the overflow button. Only the trace
  named that focus. The run then left
  the channel ("Left #j289-leave-1") and ended with `RELEASE_SENDS`,
  "send hook: the hold is lifted; pending posts are attempted".
- **Second run**: blocked, not run, and not tried, because 9d gives it
  no Android method. What it would need is inferred, not shown: one of
  two counted posts sent while the other stays pending.
- **Third run** (`j289-leave-3`), 03:49Z to 03:51Z: `HOLD_SENDS`, held;
  one post; `LEAVE_RACE` `attempt`, armed. The dialog said 1 post under
  `LeavePending` and showed no may-have-arrived line. Leave: the same
  `LeaveFailedMorePending`, with focus on `more-options`, as the trace
  named it (no Tab press checked it). Try again: the dialog said "1 post
  to this channel that is waiting to be sent may already have arrived"
  and showed no `LeavePending` line. **Passed, except for one check**,
  which was not run: the focus on the overflow button. Only the trace
  named that focus. Left, then `RELEASE_SENDS`.
- **Fourth run** (`j289-leave-4`), 03:52Z to 03:53Z: `LEAVE_RACE`
  `post-held`, armed at 03:52:24, no hold; then one post. The dialog's
  counts were read at 03:52:30, and the screenshot of the dialog showed
  the post as "Accepted by local transport" and no pending count.
  **Blocked, not passed** (see Not done): tried once, but the run's
  steps did not set up the state that the run checks.
  With no hold, nothing in the steps kept the post pending, because a
  post to a channel no peer has joined is accepted at once. The log has no
  `race hook:` line after the arming, so the race added nothing. The
  channel was left and the app force-stopped and launched again, so
  the race could not act later.

## Channel join and leave, 9e first pass

`j289-leave-9`, 03:54Z to 03:57Z. (`input text` lost what was typed
after the 9: the channel, typed with "9e", was named `j289-leave-9`;
each post shows only "9", and the composer was left holding
"e-post-ae-post-b".) `HOLD_SENDS`, held;
two posts; `LEAVE_RACE` `attempt`, armed. The dialog said "2 posts to
this channel are still waiting to be sent". Cancel; the dialog opened
again and said 1 post under `LeavePending` and 1 under
`LeavePendingMayHaveReached`. Nothing in it said that the older post,
the one with the attempt, was unsent. Leave: 0.6 s later the
screenshot showed "Left #j289-leave-9" and no post, and no row showed
a cancelled status. Then `RELEASE_SENDS`, a force-stop and a launch
(the app's pid 6204 before, 6677 after): Conversations empty.
**Passed, except for one check**, which this run did not show: that
neither post is sent even after the restart. No peer had joined the
channel to see a send, nothing read the app's store, and the empty
Conversations list shows only that the channel was left.

## Identities F33

Contacts written by `SEED_CONTACTS` under the first identity, with
synthetic PeerIds made for this run. One contact per broadcast:
`adb shell` passes the extra through the phone's shell, which splits a
list at its `;`, so a two-contact list seeded only the first ("contacts
hook: 1 contacts seeded").

- **Run 1, `delete-only-target`**, 04:01Z to 04:03Z: j289a1 (one route)
  and j289a2 (one route). On j289a1's page, Tab reached `route-menu:0`
  (the ring drawn on it); Enter opened the menu at `route-move:0`;
  Enter opened the picker listing j289a2 only, and "race hook: move race
  delete-only-target: deleted the one contact the picker lists". The
  picker still listed j289a2. Tab to Cancel, Enter: the route's menu
  button was no longer drawn and focus was on `route-open:0`, the
  ring on Open conversation. Shift+Tab went to `contact-save`, the
  control before Open conversation. **Passed.**
- **Run 2, `delete-chosen`**, 04:06Z to 04:07Z: j289a3 (two routes) and
  j289a4 (one route). Tab reached `route-menu:1`; Enter, Enter: the
  picker listed j289a1 and j289a4; Tab to j289a4, Enter: the
  confirmation showed, and "race hook: move race delete-chosen: deleted
  the chosen contact". Tab to Move, Enter: "Could not move this
  conversation, because your contacts changed while you were choosing."
  (`MoveRouteNotMoved`), both routes still under j289a3, focus
  `route-menu:1`, the ring on that route's menu button. Shift+Tab went
  to `route-open:1` and Tab back to `route-menu:1`. **Passed.** The
  screen reader's announcement is a desktop check.
- **Run 3, `remove-route`**, 04:08Z to 04:09Z: from that button, Enter,
  Enter: the picker listed j289a1; Enter: the confirmation showed, "race
  hook: move race remove-route: removed the route from its contact", and
  the page behind it showed one route left. Tab to Move, Enter:
  `MoveRouteNotMoved`, focus `cards-title`, the ring on the page's
  title. Tab went to `contact-options` and Shift+Tab back to
  `cards-title`. **Passed.**
- Then `FORGET_CONTACTS` `j289a*`: "contacts hook: 2 contacts
  forgotten" (j289a2 and j289a4 had been deleted by the hook). The
  Contacts page read "You have no contacts yet."

## End state

Read at 04:18Z: the same APK, the same first identity, Conversations
empty under its banner, no contact, per-app language `[]`, `zen_mode` 0,
no send-hold file in the app's data, no race armed. The app was
force-stopped and launched three times (9d's fourth run, 9e, and once
after rust-ui-dev-01's R2 check, which shared the slot); no data was
cleared. After one adb connect, a tap meant for the app's menu hit the
expand arrow of GrapheneOS's "Wireless debugging connected" heads-up
notification. It did not hit the notification's turn-off button, so
Wireless debugging stayed on. From then on, each step waited 12 s
after connecting.

## Not done

- 9d's fourth run on Android, blocked, not passed, until a build can
  keep a counted post pending without holding the sends, and then let
  that post be sent while the dialog is open. It was tried once, in a
  channel that no peer had joined: its steps did not hold the sends, so
  no post stayed pending.
- 9d's second run on Android, not tried, blocked for another reason:
  9d gives it no Android method. What the second run would need is
  inferred, not shown: one of two counted posts sent while the other
  stays pending.
- 9d's first and third runs: the focus on the overflow button after
  `LeaveFailedMorePending`, checked by where the next Tab or Shift+Tab
  lands, and F13's check with a person's hardware keyboard.
- 9e's first pass: the check that neither post is sent even after the
  restart.
- 9e's second pass, which needs the profile's payload limit lowered.
- Identities acceptance 18's four runs with `MOVE_RACE`'s other values.
- F33's other checks: Cancel, Escape and Back from the picker and from
  the confirmation, each on its own (run 1's Cancel from the picker
  was pressed only after its race had acted), and Move, and Remove
  from this contact, each with the store degraded.
- The F33 runs with a person's hardware keyboard, and TalkBack.
