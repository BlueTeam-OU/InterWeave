# Pixel 9a device run, 2026-12-28: reading that the system took a Back-gesture touch

Look acceptance 13 (`design/2026-10-16-android-look.md`) needed a
reading, on the phone, that the system had taken a touch as a Back
gesture. This run tried the possible readings and kept one: Android's
events log. Every time below is UTC. The phone's log prints its own
zone (UTC+1), and the times read from it are converted.

## The phone and the build

- **Pixel 9a**: product `tegu`, Android 17 (API 37), user build
  `CP4A.261205.008.B2`, gesture navigation (`navigation_mode` 2, the
  `navbar.gestural` overlay). Reached through `.agent-fabric/bin/phone-run`
  under the `pixel-9a` lease, 21:36Z to 21:47Z.
- **InterWeave**: the debug APK installed 2026-12-13 (`versionName`
  0.5.0, `lastUpdateTime` 2026-12-13 13:37:28 phone time). It is older
  than #924 (`273fb87c0`), so this run checks the reading only, and no
  acceptance 13 check.
- The Chats list was empty below its banner, so every touch landed on
  empty surface at y = 1400 of 2424 px (the screen is 1080 px wide).

**Every touch was injected** with `adb shell input motionevent`, one
process per event, or `input swipe`. No finger made a try.

## What was tried and not kept

- **A Perfetto input trace.** `perfetto --query` lists no
  `android.input.inputevent` data source on this user build.
- **SystemUI's gesture log** (`dumpsys activity service
  com.android.systemui/.SystemUIService`, `EdgeBackGestureHandler`).
  It writes one entry per touch-down. `mPredictionLog` gives the
  down's time and x,y. The gesture log's `alw=` read `FALSE` on every
  entry, those of the Back gestures below included. Neither says that
  the touch was taken.

## The reading kept: the events log's `input_cancel`

system_server writes an `input_cancel` line to the events log for each
window whose touch it cancels. The reason
`input channel stole pointer stream` means that a gesture monitor took
the touch. The log was read with
`adb shell "logcat -d -b events -v time -T '<mark>'"`. The mark was
taken from the phone's clock just before each try.

| try (time) | touches | screen after | `input_cancel` lines after the down |
|---|---|---|---|
| completed Back (21:43:20Z) | down at x = 1075, four moves inward to 760, up | Settings (InterWeave left) | InterWeave's `MainActivity` window; `[Gesture Monitor] swipe-up` |
| edge tap (21:43:32Z) | down and up at x = 1075 | Chats list | none |
| abandoned Back (21:43:38Z) | down at 1075, in to 880, out to 1075, up | Chats list | InterWeave's window; `[Gesture Monitor] swipe-up`. Read while the touch was still down, after the move to 880 |
| home (21:43:45Z) | `input swipe 540 2415 540 1500 200` | launcher | InterWeave's window; `[Gesture Monitor] edge-swipe` |

So a Back steal cancels the window and the `swipe-up` monitor, and a
home steal cancels the window and the `edge-swipe` monitor. Each
monitor is cancelled by the other's gesture. An edge tap cancels
nothing.

## The indicator and the steal

Down at x = 1075, then single moves to 1068, 1062, 1055, 1045, 1030
and 1000. After each move, a screenshot and a count of `input_cancel`
lines naming InterWeave (21:44:56Z onward):

| x | travel (px) | InterWeave cancelled | indicator drawn |
|---|---|---|---|
| 1068 | 7 | no | no |
| 1062 | 13 | no | no |
| 1055 | 20 | yes | no |
| 1045 | 30 | yes | no |
| 1030 | 45 | yes | yes |
| 1000 | 75 | yes | yes |

SystemUI's touch slop on this phone is 15.75 px (`mTouchSlop`). In
this run the touch was taken before the indicator showed. The
screenshot is taken after the move returns, so a drawing lag can only
make the indicator look later than it was, never earlier. This slow
try, several seconds long, then went back, though it ended at the
edge: an abandoned Back made this slowly is not one that counts.

## What this run does not show

- A finger try. Injected touches have their own timing, and acceptance
  13's controls are what show that the reading holds for a finger.
- Any acceptance 13 check. That needs a build from main at or after
  `273fb87c0`, and a hardware keyboard for its Tab steps, which this
  phone did not have on 2026-12-28.

## End state

InterWeave relaunched on its Chats list (21:47Z), the same screen as
at the start of the tries. No adb process of the login was left.
