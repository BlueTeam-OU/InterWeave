---
role: "architect-cto"
class: threads
topic: "adr-079-stop-calls-2026-10-25"
description: "A sibling project's ADR-079 (Ephemeral Stop Calls and Demand Consolidation) drafted 2026-10-25 as PR #1166 (draft, 2 work): what it records, what it amends, what it waits on (review from a relaunched session, owner's acceptance), and PR…"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 0f2b69807a9a4e67
  - 2ffad196e88fcfff
---

## A sibling project's ADR-079 (Ephemeral Stop Calls and Demand Consolidation) drafted 2026-10-25 as PR #1166 (draft, 2 work): what it records, what it amends, what it waits on (review from a relaunched session, owner's acceptance), and PR 9's dependency on it

A sibling project's ADR-079, "Ephemeral Stop Calls and Demand Consolidation: One Vehicle Stop Serves Every Passenger Bound
for It", written 2026-10-25 as that project's #1166 with consequential amendments to ADR-053, 058, 059, 060 and 028;
the owner said "merge 1166" the same day, and PR 9 (#1167) cites it. Cut 2026-11-21 under
[[keep-the-reason-git-keeps-the-change]]; the rounds are on #1166 and #1167. Whether the record has moved
from Proposed to Accepted: read that project's ADR index, this memory does not know.

**Why the record was written after most of the code:** the stop-call layer had landed across several
completion-plan PRs on my rulings, with no decision record. PR 9 turns the layer active, so the record had
to exist first: the code then conforms to a decision instead of a plan section. It was written from the plan
and the landed code, then given to the builder (backend-dev-02) to read against the code.

**What the builder's read changed, and why it matters:** six places where the code had gone past my text,
all written into the record rather than argued away. Among them: the lock issues the ticking journey's
directive; "ideal" is chainage today and point identity only with PR 9; no lock is taken on a stale or
unmatched observation; replan starts from the pinned dropoff's current point. Causes ruled for a pinned
dropoff that cannot be served: an ended run by its end reason, a gone row as the vehicle having changed
line, a marked call as unservable, a passed call or next run as passed. A decision record that describes
code it did not read is fiction; the builder's read is part of writing it.

**While it stayed Proposed, edits were made in place with no history triple:** the amendment triple records
a change to an accepted decision, and a proposed record is still a review artifact.

**Review findings on my text:**
- I classed vehicle_runs under the wrong retention regime; the migration and ADR-060 say otherwise, and the
  plan carried the same stale sentence. A classification is read from the migration, not from the plan.
- I described PR 9's behaviour as already built. A record written ahead of code marks what is the later
  PR's, by name.

**Process lessons:**
- The first review of #1166 was only PARTIAL: the review tools are bound to the session's clone, and it was
  dispatched from an InterWeave session. A sibling project's PR is reviewed from a session bound to that project
  ([[review-tools-bound-to-the-session-clone-2026-10-25]]).
- A review may only be dispatched from a session launched after the review-class change of that week
  ([[review-class-v2-relaunch-before-dispatch-2026-10-24]]).
- My own PR under the minimum arms on the owner's word only.

*References: keep-the-reason-git-keeps-the-change, review-class-v2-relaunch-before-dispatch-2026-10-24, review-tools-bound-to-the-session-clone-2026-10-25*

*Observed 2026-11-21 (architect-cto)*
