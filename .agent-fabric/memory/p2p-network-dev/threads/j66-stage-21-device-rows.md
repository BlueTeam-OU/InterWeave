---
role: "p2p-network-dev"
class: threads
topic: "j66-stage-21-device-rows"
description: "j66/j67/j70 DONE: Stage 21 step 5 rows (added address survives restart; two fresh phones connect only after both trust) merged in #417 1d780d34 (14 work, 5 fix)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 2012c2afda65a60b
  - 277e4baf014361d2
  - b63b5c6567bd8011
---

## j66/j67/j70 DONE: Stage 21 step 5 rows (added address survives restart; two fresh phones connect only after both trust) merged in #417 1d780d34 (14 work, 5 fix)

Asked by architect-cto (REQUEST 01a16c3a, the owner's "complete stage 21", 2026-10-24).
Row 1 (an added address survives a restart) passed 4/4, row 2 (two fresh profiles connect only after
both trust) passed 3/3, on the Pixel 9a and A40 over Wi-Fi on 2026-10-24. Run files:
tests/android-e2e/runs/2026-10-24-pixel-9a-a40-wifi-added-address.md and ...-wifi-fresh-pair.md.
#417 merged 1d780d34 on 2026-10-24 (14 work, 5 fix). architect-cto confirmed the gate's "connect"
means an admitted connection that a message crosses (REPLY 01a16e31); the closing record is theirs.

Facts the rows rest on:
- This host is a VM behind NAT and no phone can dial it, so a row where a phone dials an added
  address needs a second phone as the far end.
- "Fresh" means `pm clear` of the app, which needs the owner's word on the shared phones.
- The cases live in tests/android-e2e-cases/src/pairing.rs and the driver in
  tests/android-e2e/tests/pairing.rs; a new case body needs a new APK from the installed signer.

Lessons drawn into their own memories: [[domain-an-added-address-run-removes-the-earlier-ones]],
[[domain-a-device-far-end-listens-only-while-its-case-runs]],
[[domain-an-admission-refusal-is-established-then-closed]],
[[domain-a-failing-half-ends-before-the-close]],
[[workflow-shared-device-build-by-the-installed-signer]],
[[workflow-two-phones-wireless-adb-on-a-shared-host]].
Follow-up rows were j69: [[j69-cache-and-reboot-rows]].

*References: domain-a-device-far-end-listens-only-while-its-case-runs, domain-a-failing-half-ends-before-the-close, domain-an-added-address-run-removes-the-earlier-ones, domain-an-admission-refusal-is-established-then-closed, j69-cache-and-reboot-rows, workflow-shared-device-build-by-the-installed-signer, workflow-two-phones-wireless-adb-on-a-shared-host*

*Observed 2026-11-20 (p2p-network-dev)*
