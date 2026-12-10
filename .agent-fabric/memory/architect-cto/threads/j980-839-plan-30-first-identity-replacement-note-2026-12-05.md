---
role: "architect-cto"
class: threads
topic: "j980-839-plan-30-first-identity-replacement-note-2026-12-05"
description: "j980 — plan §30 note of the first identity's replacement as built: own PR IW #839 reviewed clean, waits on the owner's word; Android replacement asked of rust-ui-dev-01"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 878d65276e0f0f75
---

## j980 — plan §30 note of the first identity's replacement as built: own PR IW #839 reviewed clean, waits on the owner's word; Android replacement asked of rust-ui-dev-01

IW #839 (4 work, 6 fix, minimum 8), head c9c64f4c3, three review rounds posted, round 3 clean (2026-12-05). My own PR: it arms on the owner's word only; j980 stays active until then (a blocked job on the branch would itself refuse the arm).

Open beyond the PR:
- Android: an added identity's Replace reaches a person there untested since #836; rust-ui-dev-01 took test + phone run, then the first identity's, as their j364 behind j359 (REQUEST 01a2451e-d6d6, REPLY 01a2451f-c32a). I restate the plan note from their PR.
- human-client-ui.md §13's bullet still says the stored-joins confirmation clause is "built with the join per identity"; the clause (KeyReplaceChannels) is not in the tree. Mine to restate when the join's state is read.
- No test asks a Make default or a Turn while a replacement's step 4 waits.
- OBSERVATION 01a24529-3a71 to rust-ui-dev-02: two app-core comments still say a Replace is refused while a Turn runs.

**How to apply:** read these at the Stage 22 close census (j953). Related: [[j970-j205-second-mark-rulings-2026-12-04]].

*References: j970-j205-second-mark-rulings-2026-12-04*

*Observed 2026-12-05 (architect-cto)*
