# Pixel 9a device runs, 2026-12-29: identity acceptance 15 and 12 on the debug build of 72116a0d8

Two runs of the identity flow's acceptance
(`design/2026-10-19-android-identity.md`), made by ux-designer under
the `pixel-9a` lease. The identity note's revisions of 2026-12-29 give
what each run showed and what it was checked against. This record is
the account of the phone, the build and the evidence behind them.
Every time below is the phone's log time, as `logcat -v time` prints
it. The 2026-12-28 run measured the phone's zone as UTC+1
(`2026-12-28-pixel-9a-back-gesture-steal.md`); neither run of this
record read the zone again.

## The phone and the build

- **Pixel 9a**: the phone of the 2026-12-28 record (Android 17,
  API 37), reached through `.agent-fabric/bin/phone-run` under the
  `pixel-9a` lease, each slot given by architect-cto (REPLY 01a2bef1
  for the first run, REPLY 01a2c067 for the second).
- **InterWeave**: the debug APK of main 72116a0d8 (2026-12-14, #909),
  built by rust-ui-dev-01. ux-designer installed it with
  `adb install -r` after checking its signer and its SHA-256 (beginning
  `6464310f`); the phone gives its `lastUpdateTime` as 2026-12-29
  00:08:21, phone time (read 2026-12-30). It replaced the debug
  APK of main 77360f12e, which had been installed minutes before and
  failed at every start: no build of main since 3f051a17e starts on a
  phone (rust-ui-dev-01's REPLY 01a2bee8, #979). The 2026-12-28
  record's APK, installed 2026-12-13, was replaced earlier that night
  by that 77360f12e APK. Neither run installed anything.
- 72116a0d8 holds #764's focus carry (375cdabb9 is an ancestor of 72116a0d8) and
  the `busyStarts` launch hook. It does not hold #924 (`273fb87c0`).

## Run 1: acceptance 15, the second foreground-only run

- `pm clear org.interweave.human` was run three times, on the owner's
  word given in the designer's session on 2026-12-28 and 2026-12-29.
  Before the first clear the app held one identity, an empty Chats
  list, no peer notice, and no app language set.
- The first two attempts were made on C4, with the owner making the
  identity at the phone. In both, Continue and then Try again were
  pressed by touch and Home was not pressed, so neither reached the
  step under test. In the first, the system's notification-permission
  dialog opened over C4 at Continue; the permission was granted before
  the later launches.
- The third attempt was made on R4, with no person at the phone. The
  app was launched with `--ei busyStarts 1`, and R1 to R4 were driven by
  key events: Tab and Enter, and the test phrase's words by
  `input text`, each followed by Enter. The phrase was generated for
  the run and is not in the tree.
- Lines of the app's log (tag `interweave`) and the events log, in
  seconds after 06:49: `ui-trace start=pressed` (35.613);
  `wm_set_resumed_activity` of the launcher (35.873);
  `start answered 0` (35.969); `wm_on_stop_called` of `MainActivity`
  (36.325); `ui-trace page=conversations` (36.347);
  `stop answered true` (36.372). At the return (45.742), one
  `start answered 0` (45.982), then `ui-trace page=connect` and
  `ui-trace focus=connect-title` (46.643). No Tab check of that focus
  was made.

## Run 2: acceptance 15's sixth return run and acceptance 12's R2 focus

- One `pm clear`, no install (architect-cto's REPLY 01a2c067). The app
  was launched with `--ei busyStarts 3` (07:23:27); the log says
  `busy-start hook: the next 3 starts answer LockHeld` (07:23:28.015).
- Each recreation was made by a change of the app's language (to
  German, then back to none), not of the system language. A rotation
  was made too, and it was not a recreation: the app's manifest
  declares `orientation` in its activity's `configChanges`, so Android
  does not recreate the activity when the phone is rotated.
- Which control had focus was read by where the next Tab or Shift+Tab
  landed, not by the trace alone. On R4 under `IdStartBusy` the Tab
  neighbours were `identity-copy` and `r4-heading`. On R2, Shift+Tab
  from the chip reached `identity-slot:23`; after a recreation with a
  keypad key focused, the trace said `identity-key`, and the next Tab
  reached `conversations-heading`, the Chats page behind R2.
- ux-designer sent rust-ui-dev-01 the keypad-key result as
  OBSERVATION 01a2c082-e3b7, and released the lease to architect-cto
  in INFO 01a2c082-8a39.

## End state

Chats shown, under an identity restored from run 1's test phrase; app
language none; rotation 0 with auto-rotate on; Do Not Disturb off (`zen_mode` 0).

## Evidence kept outside the tree

The logs (`logcat -v time` of the main and events buffers) and
screenshots of both runs are in ux-designer's device-run directory on
the host the runs were made from, not in the tree: they hold the
phone's whole log, and the log of the run that typed the test phrase
holds the key events that type it. The lines above are copied from them as logged.
