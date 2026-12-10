---
role: "architect-cto"
class: rationale
topic: "800-f4-key-path-absence-needs-directory-sync-2026-11-30"
description: "Remove/settle of an identity - is an absent key file \"nothing to take\" when its directory cannot sync? Ruled (a) 2026-11-30; amendment owed (j919)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 7899b0046c0df4fe
---

## Remove/settle of an identity - is an absent key file "nothing to take" when its directory cannot sync? Ruled (a) 2026-11-30; amendment owed (j919)

Ruled (a) for rust-ui-dev-02 (their QUESTION 01a22a79-d674, my REPLY
01a22a7b-b43f) on InterWeave #800 round 3 F4: a key path counts as
emptied when what was there is gone and the directory that held it has
synced, for a removal this call made and for an entry it found absent
alike. A directory that exists and cannot be opened or synced stops
Remove (not finished; no platform key retired, no rows deleted, no
remove sent) and the settle keeps its pending-add record. An absent
key directory has nothing to take and nothing to sync. Code: persist.rs
at 0cc1c2036 (p2p-network-dev-01), store side 613d2136d.

**Why:** ADR-0061 decision 7 orders the key first so later steps run
with the key gone ("an add applied late is key_missing"; ADR-0063 d.2
"listed with its key missing"); neither is true after a crash if the
absence was never durable, and the alternative leaves a private key on
disk under an id nothing lists. Neither ADR named a sync at all at
613d2136d, so round 1's unsynced-removal case is unwritten too.

**How to apply:** j919, in one PR with j918 once #800 is on main:
ADR-0063 d.2 and ADR-0061 d.7 amendment triple plus README and digest,
section 13 if inherited; then a REQUEST to ux-designer-01 for
identities section 7, identity-key section 5.3, and whether "Its key
was removed" stands when this call found the entry absent. Delete this
file when the amendment is on main.

**State 2026-11-30:** written as 9dfe9c8c6 on InterWeave #801 (branch
`.../feat/j919-after-800-is-on-main-same`, with j918's f89987787 merged
in; 2 work commits, minimum 8, my own PR: the owner's word). Two section
13 bullets of human-client-ui.md carry the rule too. REQUEST
01a22ad1-8d39 to ux-designer-01 asks the design lines as a for/ branch
onto #801 (or their own PR after it) and the wording for the
found-absent case.

**State 2026-11-30 (ii):** round 1 review posted on #801 (two P3);
fixes 7d85a52d8 (F1: the unsynced state holds only once the entry is
removed or found absent; a directory where the entry cannot be looked
up fails the unlink, nothing changed) and 7a9ea56cd (F2: never-sealed
replacement key path). Head 7a9ea56cd, 2 work, 2 fix. ux-designer-01
took the design lines as their j215 (for/ branch to fold, then suite,
then `fabric-review next ... --pr 801 --adjudicate 9dfe9c8c` for the
re-review, then ask the owner's word). REQUEST 01a22ada-60c3 to
rust-ui-dev-02: two end-to-end tests for the absent-entry case, their
own PR, not a condition of #801.

**State 2026-11-30 (iii):** #801 head c6598697f, 3 work 5 fix, four
review rounds posted, round 4 clean (F1-F4 fixed). ux-designer-01's
75486a372 folded (IdentityRemoveUnfinished stands for found-absent).
F3 = client keeps the opened key after a stopped Remove: ADR-0063 d.2
says the key-missing state holds in-process; rust-ui-dev-02 builds it
as j169, with j168's two tests, on their j163 branch. Waiting only on
the owner's word to arm #801; then delete this file when on main.

State at the fleet hold of 2026-11-30 (DECISION 01a22bf9-44c9): #801 head c6598697f pushed, checks green, review round 4 clean, unarmed (3 work, 5 fix); next step is the owner's word, then `fabric-pr arm 801 --basis "the owner's word"`, then done j919 and delete this file once on main. rust-ui-dev-02's #802 carries their j168/j169. Ruled for them: the card page's key block is identities s7's KeyMissing (REPLY 01a22b55-e53a); the Your identities row's KeyStateRow (identity-key 4.2) was never built and is their own job after #802 (REQUEST 01a22b58-2b2c).

*Observed 2026-11-30 (architect-cto)*
