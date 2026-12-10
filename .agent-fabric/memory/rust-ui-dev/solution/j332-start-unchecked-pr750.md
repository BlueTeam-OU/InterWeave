---
role: "rust-ui-dev"
class: solution
topic: "j332-start-unchecked-pr750"
description: "j332 C4 IdStartUnchecked on #750 — how the PeerId comparison is wired; MERGED 2026-11-24 as 1fea407cb (14 work, 11 fix), j332/j335 done, final English is j339 on the next PR"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 4b5403c65075f728
---

## j332 C4 IdStartUnchecked on #750 — how the PeerId comparison is wired; MERGED 2026-11-24 as 1fea407cb (14 work, 11 fix), j332/j335 done, final English is j339 on the next PR

j332 (2026-11-23): PR #750, branch develop-qzapp/rust-ui-dev-01/feat/j332-interweave-c4-after-a-failed-read, 4 work commits
(7949ef8a4 ui-model, 3d5b5dd05 android-platform, 059517fc3 ui-slint, 180448d96 human-android) + fold 7848a57d1.

How it is wired:
- ui-model: C4 offer state No/Yes/Withdrawn + `unchecked`; press = [Discard, StartService] (no new Effect, so the
  presence gate and cancelled-prompt path stay the same); `IdentityFlow::start_expects()` names C4's PeerId for the press,
  IdStartBusy's Try again and a return's retry.
- android-platform `start_resealed_expecting`: compares after unlock, before reseal; `IdentityRefused::NotExpected`;
  always FirstRun::Refuse.
- human-android `unchecked_start.rs` (pure, host-tested) holds ExpectedStart until the start answers; jni reads it once
  at entry; refusal code -15 NOT_EXPECTED (Native.kt has no constant).
- ui-slint: C4 uses the page's `secondary` slot + `footnote`; app.slint unchanged.

Open: review round 1 dispatched; QUESTION 01a20aa2 to ux-designer-01 (mismatch/Unavailable answered after the 10 s bound
is not in design section 6); 4 work < minimum 8, so arming needs architect-cto's AUTHORIZES; placeholders need
language-culture-en. Device acceptance 12/15 unverified.

Full-suite note: tests/support net::search_skips_a_port_something_listens_on failed once with AddrInUse during
post-crash load and passed 5/5 on rerun; its doc already names the cross-account claim gap, so it is not a finding.

2026-11-24: ARMED at ee4b4270a (14 work, 11 fix; reviews r3 6037557303 + judgement 6037668074, re-reviews 6039606773, 6039654649).
Round 1 (d0ff..7848a57d1) could not be posted: after a fold the full review's base must be the merge-base (here 0a048280f).
Built since: comparison outlasts the bound (process-wide ExpectedStart, cleared only by a compared start that ran; `ran`
blocks re-arming), Chats' compared Refused notice, start_wait.rs (a hold waits only on a start asked under it),
R4's Continue after K1 ends the comparison (Q17). Design text: ux-designer #753.
Open: j337 (android-e2e-cases close flake), low job for 2 carried P3 docs, final English REQUEST 01a20da8 to language-culture-en.
MERGED 2026-11-24 as 1fea407cb (14 work, 11 fix). j332/j335 done; final English (REPLY 01a20daf, IdStorageUnknownRestore
last sentence "That phrase restores this PeerId.", Supplier-Review line in the reply) is j339 on the next PR with j338, j337.

*Anchors: `interweave:crates/human/android-platform/src/identity.rs::start_resealed_expecting`, `interweave:apps/human-android/src/unchecked_start.rs::unchecked_answer`*

*Observed 2026-11-23 (rust-ui-dev)*
