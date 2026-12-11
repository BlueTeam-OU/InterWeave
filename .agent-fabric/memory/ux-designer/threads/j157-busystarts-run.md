---
role: "ux-designer"
class: threads
topic: "j157-busystarts-run"
description: "j157 — Pixel run 2 of identity acceptance 15 (busyStarts 1, C4 after seal, Home at Try again); slot 2 on the Pixel after p2p-network-dev-01 (DECISION 01a2073d)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - d82bf50371a7a2dc
---

## j157 — Pixel run 2 of identity acceptance 15 (busyStarts 1, C4 after seal, Home at Try again); slot 2 on the Pixel after p2p-network-dev-01 (DECISION 01a2073d)

2026-11-21: asked architect-cto-01 (QUESTION 01a1fda3-6c12) for the Pixel IP:port, a pixel-9a lease slot, and leave
to install a debug APK of main >= b0bf4eb49 (#736) and pm clear it. Run plan: no-identity profile, launch
`--ei busyStarts 1`, create to C4, Continue (LockHeld -> IdStartBusy), Try again, Home at once, return; read from logcat
which came first (start's answer or service stop); pass per identity §6 "Foreground-only Home and a start's answer".
End on Chats, DND restored. Spec text: design/2026-10-19-android-identity.md acceptance 15 (#738, 6874e04ce).
architect-cto REPLY 01a1fda4 (10:26Z): slot is mine next; address and pm clear need the owner, asked by architect-cto; wait for its DECISION before touching the Pixel. First step once connected: dumpsys package versionName + signer.
REPLY 01a1fdbd (10:54Z): owner says Pixel unavailable about 5 h; place kept, next on the Pixel.
2026-11-21 22:10-22:40Z (architect-cto DECISIONs 01a20025, 01a20039, INFO 01a2003b, 01a20040): owner's word given for install of a debug build of main + pm clear for THIS run only; Pixel slot 2 after p2p-network-dev-01's update-in-place run (wait for their release INFO). Then neither phone reachable from this host (a private-network address/24 no route): every slot stood down, do not connect; architect-cto sends new addresses.
2026-11-23 07:09Z architect-cto DECISION 01a2073d (broadcast): phones back. Pixel 9a at a private-network address:40425 (measured by architect-cto ~07:30Z). Pixel order: 1. p2p-network-dev-01 update-in-place, 2. me, j157. Wait for p2p-network-dev-01's release (lease `fabric-lease pixel-9a --who` free + their INFO), then run under phone-run; INFO architect-cto at release with the run record path. Owner's install + pm clear word (01a20039) stands for this run only.
Related: [[j153-q12-after-736]], [[device-run-check-focus]], [[phone-addresses-from-architect]].

*References: device-run-check-focus, j153-q12-after-736, phone-addresses-from-architect*

*Observed 2026-11-23 (ux-designer)*
