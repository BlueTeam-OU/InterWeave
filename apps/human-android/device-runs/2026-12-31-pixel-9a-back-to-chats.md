# Pixel 9a device run, 2026-12-31: Back to Chats after a touch or the Back gesture

Look acceptance item 24 (`design/2026-10-16-android-look.md`, §11)
has a case that begins "a touch on the back arrow while no ring is
drawn, or Android's Back gesture whether a ring is drawn or not". In
that case, focus goes to the row of the conversation that the person
leaves, and on the phone a screenshot shows no ring. This run is that
case's phone check. Every time below is UTC, except the one marked
"phone time": the phone's clock and log print UTC+1, and the other
times read from them are converted.

## The phone and the build

- **Pixel 9a**: Android 17, user build `CP4A.261205.008.B2`, gesture
  navigation (`navigation_mode` 2), 1080 × 2424 px at 420 dpi. Reached
  through `.agent-fabric/bin/phone-run` under the `pixel-9a` lease,
  07:23Z to 07:45Z, each command under its own lease.
- **InterWeave**: the debug APK built from `2de113446`, installed
  2026-12-30 (`versionName` 0.5.0, `lastUpdateTime` 2026-12-30 13:56:25
  phone time), not reinstalled for this run. Between `2de113446` and
  origin/main at `fb5f31583`, nothing under `crates/human/` or
  `apps/human-android/` differs except one device-run record, so the
  app ran main's client code.
- **No hardware keyboard.** Where this record says Tab, Shift+Tab or
  Enter, it means a key event injected with `adb shell input keyevent`
  or `input keycombination`. Such an event takes Android's key path, so
  it ends touch mode like a keyboard key, but this is not a keyboard
  run: item 24's keyboard rows are not checked here.
- **Every touch was injected**: taps with `input tap`, the Back gesture
  with `input swipe 5 1200 500 1200 150` (from the left edge). No step
  used a finger. After an injected tap, `dumpsys input` read
  `TouchMode: 1` (07:43:21Z), so the taps put Android in touch mode like
  a finger.

## Setup

The Chats list was empty below the "cannot reach anyone yet" banner.
Three channels were joined under the one identity the phone holds, in
the order `#j294-1`, `#j294-2`, `#j294-3`, each through Chats ⋮, Join
a channel, the ID typed, Join, and then the conversation's back arrow. Chats
then listed, top to bottom, `#j294-3`, `#j294-2`, `#j294-1`: the middle
row, `#j294-2`, is neither first nor last, as item 24 asks.

The debug build logs `ui-trace focus=<item>` lines (logcat tag
`interweave`). On Chats they name a row as `conversation:<n>`, counted
from the bottom of this list: `conversation:0` is `#j294-1`,
`conversation:1` is `#j294-2`, `conversation:2` is `#j294-3`. A trace
line names the model's focus, not where the platform draws the ring, so
each step below is judged by the screenshot and by where the next Tab
lands, never by the trace alone.

## Steps and results

| step (time) | how the conversation was opened, and its state before leaving | how it was left | screenshot after leaving | next Tab | result |
|---|---|---|---|---|---|
| 3 (07:28:15Z) | `#j294-2`, by a tap on its row; no ring | a tap on the back arrow | Chats, no ring | first Tab: no ring and no trace line; a second Tab: ring on `#j294-1` | met; see "The first Tab after step 3" below |
| 3b (07:30:38Z) | `#j294-2`, by a tap; no ring | a tap on the back arrow | Chats, no ring | ring on `#j294-1` | met |
| 4 (07:29:38Z) | `#j294-2`, by a tap; no ring | the Back gesture | Chats, no ring | ring on `#j294-1` (a second Tab: the "Conversations" title) | met; no events-log reading (see "The system took the gesture" below) |
| 4b (07:30:56Z) | `#j294-3`, by Enter on its row, reached by Shift+Tab; no ring drawn in the conversation | the Back gesture | Chats, no ring | ring on `#j294-2` | met, but outside item 24's setup: `#j294-3` is the first row |
| 4c (07:32:35Z) | `#j294-2`, by Enter on its ringed row; no ring drawn in the conversation | the Back gesture | Chats, no ring | ring on `#j294-1` | met |
| 4d (07:33:44Z) | `#j294-2`, by Enter, then Tab: ring on the back arrow | the Back gesture | Chats, no ring | ring on `#j294-1` | met: the gesture made while a ring was drawn |

In every step, Tab put the ring on the row after `#j294-2` (after
`#j294-3` in 4b); in step 3 this was the second Tab. That shows that
the row of the conversation just closed held focus. No screenshot after
leaving showed a ring.

**The system took the gesture.** For 4b, 4c and 4d the events log
(`logcat -b events`, read from a mark taken on the phone's clock just
before the swipe) gave the two lines that the 2026-12-28 record
(`2026-12-28-pixel-9a-back-gesture-steal.md`) names for a Back steal:
`input_cancel` for InterWeave's `MainActivity` window and for
`[Gesture Monitor] swipe-up`, both with
`reason=input channel stole pointer stream`. Control: a tap at the same
edge (x = 5, y = 1200, 07:43:24Z) gave no `input_cancel` line. Step 4
has no such reading: the script failed to take the clock mark (a
quoting error), so the log was read without a mark. Step 4's screen
change (the conversation closed) shows that the gesture went back, not
that the system took it.

## The first Tab after step 3

After step 3's tap on the back arrow, the first injected Tab drew no ring
and logged no `ui-trace` line. The second Tab drew the ring on
`#j294-1`, and a `dumpsys input` read after it gave touch mode off.
The same sequence in step 3b, about two minutes later, drew the ring on
the first Tab, and so did step 4's. So in one of these three steps (3,
3b and 4), the first Tab after a touch had no visible result. The cause
was not found. Cases of item 24 and of other items check that "one Tab"
draws the ring on the row after; if a keyboard run sees a first Tab that
draws nothing, that check fails there. This run does not show whether a
hardware keyboard's Tab does the same.

## Seen, not judged here

- **A channel that was left.** After each channel was left (⋮, Leave
  channel, Leave) and the back arrow tapped, Chats no longer listed it
  and the trace named `conversations-heading`. Item 24's case for a
  channel left while open names the "Conversations" title. This run did
  not judge that case: the trace is the model's focus, no Tab was pressed
  to see where the next ring lands, and no keyboard was used.
- **Opening a conversation by Enter** drew no ring in the conversation,
  and the trace kept naming the list row (`conversation:1`) until a Tab
  moved focus to the back arrow.
- **Opening Peers or Your card from Chats ⋮** after the channels were
  left logged `ui-trace page=conversation` in the same millisecond as
  `page=peers` or `page=cards`. Before the channels were joined, it
  logged only `page=peers`.

## The phone before and after

Read before the first change (07:23Z) and after the clean-up (07:39Z,
Your card at 07:43Z): Chats empty below the banner; Peers "No addresses
yet"; Contacts "You have no contacts yet"; Chats ⋮ showing no identity
switcher, and Your card showing one identity (read after the run only).
The before and after screenshots of Chats, its ⋮ menu, Peers and
Contacts are identical below the status bar. Nothing was posted. No
peer, contact or identity was added. No setting was changed, and the
app was neither reinstalled nor cleared. The app was left on Chats.

## What this run does not show

- Any keyboard row of item 24: the phone had no hardware keyboard.
- A finger: every touch and gesture was injected.
- TalkBack: blocked until the build has an accessibility tree (item 19).
