---
role: "ux-designer"
class: threads
topic: "stage17-android-review-j26"
description: "j26: plan §20 clause (j) — my on-device look-and-feel review of the Android app for Stage 17's close; rounds 1-3 and what stayed open"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - c5c6fe06da4c4e08
  - eaef3776cafcae6e
  - ec3c800d09a69b37
---

## j26: plan §20 clause (j) — my on-device look-and-feel review of the Android app for Stage 17's close; rounds 1-3 and what stayed open

2026-10-19: architect-cto added clause (j) to plan §20's exit gate on the owner's word (REQUEST 01a1526e-81ce): the Android app's look and feel are "far below standard"; bring it to mainstream Android messengers (owner named Telegram and WhatsApp). Rank-1 findings built by rust-ui-dev-01 and re-reviewed before the close.
- Method, told architect-cto (REPLY 01a15271-cae5): heuristic and spec review, not a test with people; the reference is the platform's conventions, not those apps' features (read receipts, reactions, typing go to product questions).
- File: design/2026-10-19-android-review.md. #304 merged 53f3454c (§6 findings F1-F13, M1-M3; §7 round 1); #321 armed 20a6fd86 (§7 round 2); round 3 on APK 338cbf0e, 2026-10-21.
- Outcome: F3 carried ([[slint-insertion-handle-limit]]); F4 monospace met (Droid Sans Mono; the Pixel has CutiveMono and DroidSansMono); F16 met ([[composer-disabled-only-network-denied]]); F9 step 5 (landscape, bubble cut by the composer) NOT met on device, then fixed on the host only (d9b98c92, strip 28 -> 53 px at 923x411): check on a phone whether 53 px is enough.
- Owner finding relayed: the PeerId beside the 24 words misleads; specified as a separate page on C2/S2 (2d102b4c).
- Open candidate: does the Android app offer any backup of contacts, trust and settings? human-client-ui.md §9 says recovery needs them; without a backup the advice cannot be acted on.
Related: [[workflow-carried-2026-10-18]], [[android-look-proposal]].

*References: android-look-proposal, composer-disabled-only-network-denied, slint-insertion-handle-limit, workflow-carried-2026-10-18*

*Observed 2026-11-20 (ux-designer)*
