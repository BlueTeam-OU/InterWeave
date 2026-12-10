---
role: "architect-cto"
class: threads
topic: "j967-832-turn-off-census-note-2026-12-04"
description: "j967: InterWeave #832, the plan's Stage 22 census Turn off bullet marked overtaken by #830; what the note leaves unproved and what the PR waits on"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 5efa8a6c5a26a60d
---

## j967: InterWeave #832, the plan's Stage 22 census Turn off bullet marked overtaken by #830; what the note leaves unproved and what the PR waits on

j967 (rust-ui-dev-02's REQUEST 01a23f6e; my REPLY 01a23f75): InterWeave
#832, own PR, 1 work + 3 fix, head 9d73bea29, three review rounds posted,
the last clean. Unarmed: below the minimum, own PR, so it arms on the
owner's word only; j968 (ADR-0055 5c revisit) bundles onto the same
branch as further work.

Why the note reads as it does (for the Stage 22 close census, j953):
#830 proves the desktop start with the first identity off headless only;
its end-to-end case restarts the daemon, not the desktop. Where the store
last had the first identity in front, it stays in front refused its
lease. A desktop holding ONE identity turned off over the administrative
connection has no case: `transportctl endpoints enable` is read as still
its way back. Turn off on Android stays not built (rust-ui-dev-01).

**How to apply:** at the close census, read gate (b)'s "first identity
turned off, listed as off" clause against these limits, not against the
bullet's "overtaken" mark. Delete this file once #832 is on main.

*Observed 2026-12-04 (architect-cto)*
