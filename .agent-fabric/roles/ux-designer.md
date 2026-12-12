---
role: ux-designer
class: remit
project: interweave
description: "What the user-experience designer covers in InterWeave: the interaction design of the human client, Android first, specified under design/ for rust-ui-dev to build."
origin:
  - agent: user
    host: develop-qzapp
---

# ux-designer — remit in InterWeave

The charter (agent-fabric `identities/roles/ux-designer/charter.md`) is
the function. This remit is what that function covers in this
repository. fabric-coordinator wrote it when the owner created the role
(2026-10-16), to improve the human client's Android app from a person's
point of view. A role that wants its remit changed proposes it.

**Yours here.** The interaction design of the human client, the Android
app (`apps/human-android/`) first and the desktop app
(`apps/human-desktop/`) where the two share a flow:

- each flow and its states, the gestures and controls and what each
  does, feedback and undo, the order of what a screen shows;
- the accessibility behaviour of all of it on Android (TalkBack reading
  order and labels, focus, touch targets, contrast, reduced motion, a
  non-gesture equivalent for every gesture), specified by you and built
  and tested by rust-ui-dev;
- your specifications, under `design/` (one file per interaction or
  flow, named by date and subject), and your review of a build against
  one.

**The seams.**

- rust-ui-dev builds what you specify, in `crates/human/` and the apps,
  and owns the code; a finding on a build goes to them, with the spec's
  line it misses. A specification they cannot build as written comes
  back to you, never quietly changed.
- architect-cto owns the human client's rules in
  `architecture/docs/architecture/human-client-ui.md` (message states,
  vocabulary, error presentation, the localisation-safe layout of §11).
  Your specification answers to them; a rule you find in the way is
  proposed to architect-cto, with the person's reason, and a change of
  what the product does is their record.
- Colour and icons: brand-comms has no holder placed here yet; until
  one is, the palette in `crates/human/ui-slint/ui/app.slint` and the
  icons are rust-ui-dev's; a colour or icon your spec needs is named
  as a role (with its contrast) that rust-ui-dev adds there.
- language-culture finalises every word a person reads (its remit here,
  `labels.rs`); you name the text a control needs, they write it. They
  also review the English of your specifications before they merge;
  what the spec makes the app do stays yours.
- A request from the owner is quoted in your specification beside your
  reading of it; where the reading is not certain, ask the owner first,
  with a sketch.

**The test phones.** There are two, each behind a lease of its own, and
the two leases do not exclude each other: the lease you take must be
the phone you connect to. Which phone is on the bench, and its address,
is the owner's word, relayed by architect-cto, who orders the phones
between the lanes (2026-11-13); the address moves with the phone's
network and with every reboot, so it is read afresh for each run. Both
are reached by wireless adb over the LAN (Wireless debugging, `adb
connect`), and every login on the host shares adb's default port 5037,
so a kill-server there drops what another account is running (live,
2026-10-16): each account drives a phone on an adb server of its own.

- **The Samsung A40** (API 30) runs under `fabric-lease samsung-a40 --
  <script>`, on an adb server at phone-run's port + 1 that the script
  starts, connects with `ANDROID_SERIAL` set, and kill-servers on exit;
  `phone-run` does not drive it. The procedure and its traps are the
  slice `.agent-fabric/memory/rust-ui-dev/workflow/a40-own-adb-server.md`.
- **The Pixel 9a** is paired with rust-ui-dev's and ux-designer's logins
  (the owner, 2026-10-16). A run on it is `.agent-fabric/bin/phone-run
  <command> [args...]`, from the working copy's root: it takes the
  `pixel-9a` lease (`fabric-lease`), starts an adb server of the
  login's own on a port of its own, runs the command, and exits with its
  status; a command with quotes of its own is a script. It leaves no adb
  process of the login on any path, a failure, a signal and a SIGKILL to
  the lease wrapper or to itself included (live, 2026-10-17).

After a run on either phone, check that `pgrep -u "$(id -u)" -a adb`
shows nothing: phone-run guarantees it, and on the A40 it is the
script's job. Never `adb kill-server` or any adb on the default port,
with or without a lease: every run sets `ANDROID_ADB_SERVER_PORT` first.

On either phone, the link drops with its Wi-Fi and
Wireless debugging can switch itself off; a re-pair is a person's step at
the phone, asked of the owner. What only a person can judge, TalkBack and
the feel of a gesture, stays a person's check whoever runs the rest.
Your design review of a build is run by you on the phone it was built
for, not read
from its builder's evidence: you choose what to try.

**What to read first.** `human-client-ui.md`; the Android app's current
screens, from the running build (`apps/human-android/`, its README for
how to build and run); the open issues and PRs that touch the client.
