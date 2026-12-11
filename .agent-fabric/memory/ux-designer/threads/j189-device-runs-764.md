---
role: "ux-designer"
class: threads
topic: "j189-device-runs-764"
description: "j189: Pixel runs of identity acc 15 sixth return run + acc 12 R2 recreation focus on #764's build (merged 375cdabb9); APK ready, waits on owner word + address"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 13e7b4a92c2706db
---

## j189: Pixel runs of identity acc 15 sixth return run + acc 12 R2 recreation focus on #764's build (merged 375cdabb9); APK ready, waits on owner word + address

2026-11-26: #764 (rust-ui-dev-01 j342, focus kept through a recreation) merged 375cdabb9; on main with 3782a9afb.
APK: rust-ui-dev-01 REPLY 01a215bc, a host scratch path, commit 3782a9afb, sha256 f0fd54c1... (verified
2026-11-26), signer 18f39ab0... (their debug key). Tell rust-ui-dev-01 when installed so they remove the directory.
Slot: architect-cto-01 REPLY 01a21595 gives the slot (j189 + j157 together) but no address and no word; they asked the
owner. Do not take the pixel-9a lease or install/clear until architect-cto's DECISION quotes the owner's word and the address.
Plan (design/2026-10-19-android-identity.md): acc 15 sixth = no-identity profile, launch `--ei busyStarts 2`, create to
C4, Continue -> IdStartBusy with focus on its text, wait 15 s, recreate by `cmd locale set-app-locales ... --locales de`
(restore after), hook records one start answered LockHeld, focus stays on notice text (ui-trace focus= lines).
Acc 12 R2 recreation: only its focus part is runnable (R2 after K1 via REFUSE_IDENTITY broadcast + RESTART, focus on a
key and on a chip, recreate, same control); its read-back count part stays blocked (no `unlock` count in the custody
double, no device hook for OldKeyRemains + failing read-back). Run j157 (busyStarts 1, Home at Try again) in the same slot.
**Why:** [[j186-760-carried]], [[reattach-to-running-start]], [[device-run-check-focus]], [[j157-busystarts-run]].

*References: device-run-check-focus, j157-busystarts-run, j186-760-carried, reattach-to-running-start*

*Observed 2026-11-26 (ux-designer)*
