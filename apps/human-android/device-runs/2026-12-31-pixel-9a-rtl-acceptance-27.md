# Pixel 9a device run, 2026-12-31: right to left by the app's own language

Look acceptance 27 (`design/2026-10-16-android-look.md`, §7's RTL item)
owes screenshots on the Pixel 9a in a right-to-left locale. This run
made the app right to left through its own per-app language, with no
system or developer setting, and recorded which places mirrored. Every
time below is UTC.

## The phone and the build

- **Pixel 9a**: product `tegu`, 1080 × 2424 px at 420 dpi, system
  locale `en-IT`. Reached through `.agent-fabric/bin/phone-run` under
  the `pixel-9a` lease, 03:33:07Z to 03:39:38Z, on architect-cto's
  terms for the slot: no install, no uninstall, no data clear. The
  Android build string was not read in this run.
- **InterWeave**: the debug APK of `2de113446` (`versionName` 0.5.0,
  `versionCode` 5, `lastUpdateTime` 2026-12-30 13:56:25 phone time),
  signed by another account's debug key, so no build from this
  account could replace it. It is not a build of main. That its app
  code equals main at `fb5f31583` is inferred from the dependency
  graph: `git diff 2de113446 fb5f31583` touches no app source, and the
  `Cargo.lock` changes (zbus, zvariant) are not in
  `interweave-human-android`'s graph for `aarch64-linux-android`. The
  two APKs were not compared byte for byte.
- **The identity was fresh**: no peer address, no contact, no
  conversation. The list showed only its "cannot reach anyone" banner.
- **Right to left**: `cmd locale set-app-locales org.interweave.human
  --locales he`, from `[]` before to `[he]` for the run and `[]` again
  after, read back with `get-app-locales`. The app has no Hebrew text,
  so every screen showed its English words in a right-to-left window,
  which §7 says shows the whole mirror. `MainActivity` read the
  direction: the bars mirrored without a restart other than the
  force-stop and launch the run made.

Every touch and every typed character was injected with `adb shell
input`.

## What mirrored as §7 says

| place | right to left |
|---|---|
| Conversations bar | title and status at the right, the status icon at the right of its text, the overflow ⋮ at the left |
| overflow menu | opens from the ⋮ at the left, items aligned right |
| page bars (Peers, Add an address, Your card) | back arrow at the right, pointing right, title beside it; Your card's ⋮ at the left |
| Your card's body | avatar, Add a photo, the Name and Family name labels, the caption and Save at the right; the key fingerprint's value at the left under its right-hand label (the machine-string rule) |

## What did not mirror

§7 has the app's own words stand at the start edge, aligned by the
window's direction, on every screen.

| place | right to left |
|---|---|
| the list's "cannot reach anyone" banner | its words at the left, its Peers button still at the right |
| Peers page body | Show my address, Add an address and both paragraphs at the left |
| Add an address page body | the Address label, the hint under the field, Scan a code and Add at the left |

## The address field

Empty, its caret stood at the left; with "1." typed, it read "1." at
the left, the caret after the full stop. An address is a machine
string, and §7 has a machine-string field run left to right at the
left, so this is that rule and not the composer's no-strong case. The
"1." was deleted and the form left with Back; nothing was added.

## What this run does not show

- The composer's and a bubble's "1." order, a Hebrew message's side,
  several paragraphs' shared side, emoji alone, and a cut title's
  ellipsis: the identity had no conversation.
- Two panes and the snackbar: the phone showed one pane, and no action
  made a snackbar.
- The Peers page's address rows: the list was empty, and adding an
  address would have changed the phone's store.
- Show my address: the app sets `FLAG_SECURE` for it (`Native.kt`), so
  its screenshots are black. That is by design.
- A screen reader's or Tab's order: no TalkBack and no hardware
  keyboard were used.

## End state

`org.interweave.human` as at the start (same version, update time and
signer), per-app language `[]`, system locale `en-IT`, the app on
Conversations, left to right. adb disconnected at 03:39:38Z, and no adb
process of the login was left.
