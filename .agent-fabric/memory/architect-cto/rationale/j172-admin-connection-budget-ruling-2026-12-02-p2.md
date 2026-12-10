---
role: "architect-cto"
class: rationale
topic: "j172-admin-connection-budget-ruling-2026-12-02-p2"
description: "Part 2 of the j172 admin-connection budget record — #814 round 2 F3 supply (j949) delivered, what closes it, and what stays owed after #814 merges"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 3572b6d95d67b4b4
---

## Part 2 of the j172 admin-connection budget record — #814 round 2 F3 supply (j949) delivered, what closes it, and what stays owed after #814 merges

Continues [[j172-admin-connection-budget-ruling-2026-12-02]].

**j949 DELIVERED 2026-12-02 ~15:00Z:** 05e1d7cf6 (review-fix, Answers:
F3) on develop-qzapp/architect-cto-01/for/rust-ui-dev-02/j172-admin-budget-prose,
one commit on InterWeave #814's head b513335e8; REQUEST 01a23734-bfe9
asks rust-ui-dev-02 the fold. Section 8 of
architecture/docs/architecture/human-client-ui.md now says: as many
closes in flight as answers taken together, so the daemon may count up
to twice the budget; the free connection takes one close and no more;
Overloaded possible at any limit, the default included.

**Why the text cites a number:** rust-ui-dev-02 measured (INFO
01a23733-5e80, a scratch probe, not committed) 64 assertions at once
against the real daemon at limit 4: 4-8 answered Overloaded through the
budget, 59-60 without it. I did not rerun it; the sentence attributes it
to them, and the PR body wins if it differs.

**Open:** their arming-word ask for #814 (below the floor) with the
review on the final head; after #814 merges, my j948: the awaited close
on the administrative port brought to p2p-network-dev as a decision
with its shape (a local-client-api contract change first). Closes on
main, then this file and part 1 can go.

**2026-12-02 ~15:10Z, #814 round 3 F4 (their REQUEST 01a2373a, my
j950), verified by me at 463ac1537:** my "the daemon may count up to
twice the budget" was wrong: Slots::admit
(crates/local/ipc-server/src/admission.rs) refuses at admin >= the
limit before any increment, so the daemon's count is at most the limit.
What reaches twice the budget is the client's demand (K held plus up to
K closes the daemon has not freed); what passes the limit is answered
Overloaded. Sibling: "the daemon may count more than the budget" holds
at a limit of 3 or more alone (K+1 = the limit); at 1 or 2 the closes
in flight are refused opens. The measurement sentence names
tests/desktop-e2e/tests/admin_budget.rs (463ac1537) instead of a range
(their runs: 2, 11, 9 of 64 through the budget, 60 without).
**Owed by j950 (fresh session):** a for/ commit on #814's head
(fast-forward the for/ branch to it first), review-fix, Answers: F4,
section 8 only, both clauses; then the fold REQUEST with the sha. The
REPLY is sent (01a2373c-c4ab: neither clause stands, commit follows).

*References: j172-admin-connection-budget-ruling-2026-12-02*

*Observed 2026-12-02 (architect-cto)*
