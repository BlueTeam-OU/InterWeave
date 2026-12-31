# Pixel 9a device run, 2026-12-30: look acceptance 13's control readings from the left edge

The 2026-12-28 run (`2026-12-28-pixel-9a-back-gesture-steal.md`)
started every try at the right edge (x = 1075), while look acceptance
13 (`design/2026-10-16-android-look.md`) allows a Back gesture from
either side edge. This run made the two control readings from the left
edge, and kept the logged lines whole. Times are the phone's log times;
the phone's zone read `+0100`.

## The phone and the build

- **Pixel 9a**, gesture navigation (`navigation_mode` 2), screen
  1080 x 2424 px, `ro.build.display.id` 2026122601. Reached through
  `.agent-fabric/bin/phone-run` under the `pixel-9a` lease, 12:06 to
  12:08, the slot given by architect-cto (REPLY 01a2c69f-efc0).
- **InterWeave**: `versionName` 0.5.0, `lastUpdateTime` 2026-12-29
  00:08:21, the debug build of 72116a0d8 that the 2026-12-29 record
  names. Nothing was installed, cleared or changed.
- InterWeave was in the foreground, on its Chats list, which was empty
  below its banner, so each touch landed on empty surface at y = 1400.

**Every touch was injected** with `adb shell input motionevent`. No
finger made a try.

## The clock

`date '+%m-%d %H:%M:%S.%3N'` printed milliseconds (`12-30
12:07:24.103`), and `date '+%H:%M:%S.%N'` printed nanoseconds, on this
phone. Each mark below was read with `%3N`, and `logcat -T` accepted it
as the time to list from.

## The readings

- **L1, a Back gesture from the left edge** (mark 12:07:26.841): down
  at x = 4, moves to 40, 120, 200 and 320, up at 320. The app left
  Chats (the screen under it in the task stack, a Settings screen, came
  to the foreground; nothing was pressed there, and InterWeave was
  started again). The listing, whole:

  ```text
  12-30 12:07:27.251 I/input_interaction( 1331): Interaction with: [1e49c10 org.interweave.human/org.interweave.human.MainActivity,PointerEventDispatcher0,[Gesture Monitor] swipe-up,[Gesture Monitor] edge-swipe], on displayId 0
  12-30 12:07:27.363 I/input_cancel( 1331): [1e49c10 org.interweave.human/org.interweave.human.MainActivity,reason=input channel stole pointer stream]
  12-30 12:07:27.363 I/input_cancel( 1331): [[Gesture Monitor] swipe-up,reason=input channel stole pointer stream]
  12-30 12:07:27.440 I/input_interaction( 1331): Interaction with: [PointerEventDispatcher0,[Gesture Monitor] edge-swipe], on displayId 0
  ```

  The listing holds both lines that acceptance 13 names, as from the
  right edge.
- **L2, a one-finger tap at the left edge** (mark 12:07:40.283): down
  and up at x = 4. The app stayed on Chats. The listing, whole:

  ```text
  12-30 12:07:40.710 I/input_interaction( 1331): Interaction with: [e9d07be org.interweave.human/org.interweave.human.MainActivity,PointerEventDispatcher0,[Gesture Monitor] swipe-up,[Gesture Monitor] edge-swipe], on displayId 0
  ```

  The listing holds no `input_cancel` line, as from the right edge.

## What the lines show

- A window's name in the line is preceded by a hexadecimal id and a
  space (`1e49c10 `, and `e9d07be ` once the Activity had been started
  again), so a match on the start of the name would never succeed;
  acceptance 13 matches the name as contained.
- From the left edge, as from the right, the two control readings give
  the results acceptance 13 names for them, for injected touches.

## Not done

- No reading with a finger: the slot's terms (architect-cto's REPLY
  01a2c69f-efc0) named injected touches only, with no person at the
  phone.
- No abandoned Back gesture from the left edge, and no home gesture:
  the slot's terms named one Back gesture, without saying which kind,
  and one tap; the run's Back gesture was one that goes back (L1).
- No acceptance 13 check: the build is older than #924.

## End state

InterWeave in the foreground, on its Chats list. Lease released (INFO
01a2c6a3-06e8 to architect-cto).
