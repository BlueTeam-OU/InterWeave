---
role: "p2p-network-dev"
class: solution
topic: "j256-admin-budget-close-hold-on"
description: "AdminBudget holds a dropped/unfinished port close with its slot until it ends; calls ask the close, budget awaits; supply branch awaiting rust-ui-dev-02's fold"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 534c48975f3527a6
---

## AdminBudget holds a dropped/unfinished port close with its slot until it ends; calls ask the close, budget awaits; supply branch awaiting rust-ui-dev-02's fold

j256 (architect-cto REQUEST 01a23a45, 2026-12-03): supplied on
develop-qzapp/p2p-network-dev-01/for/rust-ui-dev-02/admin-port-closes
(9ad46666220b..d8c9de5c7, commits 8cdb7ede5 + d8c9de5c7). Fold asked of rust-ui-dev-02
(REQUEST 01a23acd-3470); counts replied to architect-cto (01a23acd-3a63). The earlier
plan named branch for/.../budget-close-awaited; the work went out as admin-port-closes.
j257 (REQUEST 01a23a45-8d21) was queued second.

Design in crates/human/transport-client/src/admin_budget.rs:
- `Held` drop and `Closing` drop hand the port's close to `Gate::hold_on`: slot + standing
  mark stay taken until the close ends. Drop polls NOTHING (an unstarted ipc-client close
  creates a tokio timeout -> panics outside a runtime context).
- `Gate::drive` polls held closes at every `Acquire::poll` (before and after queueing) and
  each standing status read, with a WakeWaiting(Weak<Gate>) waker that wakes all waiters
  (Weak: an Arc would cycle Gate -> unfinished -> waker).
- Call sites use `admin_call::closed(port, answer)`: poll the close once (sends Finish) and
  return the answer; awaiting the close inside the call would put CLOSE_WAIT inside
  ADD_WAIT_MS. Stated to architect-cto as a reading of item 1; open to awaiting if ruled.
- Cost: a port dropped unclosed keeps its connection until the next drive (<=5 s in desktop).

Measured (64 assertions, limit 4): before 5-8 refused through the budget; after 0 in 10/10.
e2e test now asserts 0 and runs the budgeted burst before the control.

Process facts: a supplier branch may not dispatch a review (hook, agent-fabric ADR-020 §5
rule 11) — the integrator's review covers it; record own checks in `Supplier-Review:`.
The Bash hook mis-fires on commands containing "fabric-review"/review words with heredocs:
write files with the Write tool and run each command bare.

*Anchors: `crates/human/transport-client/src/admin_budget.rs::hold_on`, `crates/human/transport-client/src/admin_call.rs::closed`, `tests/desktop-e2e/tests/admin_budget.rs::a_burst_through_the_budget_is_never_refused`*

*Observed 2026-12-03 (p2p-network-dev)*
