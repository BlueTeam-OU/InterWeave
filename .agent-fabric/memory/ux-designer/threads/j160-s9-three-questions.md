---
role: "ux-designer"
class: threads
topic: "j160-s9-three-questions"
description: "j160 identity note §9 — delivered on #738 (5cbc0977e..9b698953a): clearing-data loss, plural names/photos, Q16 recovery-phrase name"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - da5ba2559bf10a54
---

## j160 identity note §9 — delivered on #738 (5cbc0977e..9b698953a): clearing-data loss, plural names/photos, Q16 recovery-phrase name

j160 (2026-11-23): rust-ui-dev-01's QUESTION 01a20577 answered (REPLY 01a2057f-8ed4) in
design/2026-10-19-android-identity.md §11e, commit 5cbc0977e pushed to #738's branch.
- IdQLost/IdQNoPath now say clearing data deletes identities, contacts, messages; IdC1Point5/IdR1Settings plural.
  Words proposed: LC REQUEST 01a2057f-90e5 to language-culture-en owed.
- IdR1Settings/IdR1Body/IdQReasonRecord took LC's j393 words.
- Dropping "identity" from the phrase name (IdC1Point2, IdNotWalletSeed) contradicts §2's recorded
  architect-cto decision, so it was Q16: answered yes (REPLY 01a20581-237c), written d8010d348 on #738
  (§2 on-screen name; S1 now shows IdC1Point5 so the way to S2 says words restore the PeerId).
  LC REQUEST 01a20582-f4da adds IdC1Point2, IdNotWalletSeed, S1 reading to LC j404.
LC j404/j405 words folded add052d04 (ff) on #738. architect REPLY 01a20588-c2bc: "your PeerId" (binding word is PeerId) — applied 9b698953a. j160 delivered; #738 review+arm still waits j159 Q-bound.
**How to apply:** fold LC's words + Q16 answer onto #738 before its re-review and arm. #738's own
worktree is one commit behind (ff it). Related: [[j159-identity-key-new-identity]], [[lc-pass-before-arm]].

*References: j159-identity-key-new-identity, lc-pass-before-arm*

*Observed 2026-11-22 (ux-designer)*
