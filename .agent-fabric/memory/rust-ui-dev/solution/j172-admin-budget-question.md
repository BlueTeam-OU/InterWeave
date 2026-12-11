---
role: "rust-ui-dev"
class: solution
topic: "j172-admin-budget-question"
description: "Every human-desktop admin open goes through one AdminBudget; a dropped port is not a closed connection, so the daemon still answers Overloaded in bursts"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - b45b492f19a8a8e2
---

## Every human-desktop admin open goes through one AdminBudget; a dropped port is not a closed connection, so the daemon still answers Overloaded in bursts

j172 DONE 2026-12-02: BlueTeam-OU/InterWeave#814 merged 74ecb54c8 (6 work, 5 fix; armed on architect-cto's AUTHORIZES 01a23745-afed; 4 blind rounds).

What landed:
- `crates/human/transport-client/src/admin_budget.rs`: `AdminBudget<A>` (an AdminBinding wrapper; its own FIFO mutex+waker queue, not tokio, because layering rule 5 keeps tokio out of app-core), `budget_for` (K = L-1 at L>=3, L at 1-2, 3 unknown), one standing status port only at K>=2 (transient open-ask-close otherwise), `holders()` for composition tests.
- Desktop: `IpcSides` + `facade_over_sides`. The test `the_built_roster_and_its_add_hold_the_one_budget` counts holders: 4. CLI/channel/transportctl/Android are not wrapped.
- Architecture prose (human-client-ui.md §8, §13) is architect-cto's, folded as for/ commits.

Facts found:
- The budget hands a slot on when the port drops, but the IPC drop only aborts tasks; the daemon frees its place at EOF. So up to K closes can be in flight, and the client may ask the daemon for up to 2K. The daemon's count never passes L (admission refuses before counting).
- Measured with `tests/desktop-e2e/tests/admin_budget.rs` (real daemon, L 4, 64-burst): 2-11 Overloaded through the budget vs 59-60 without.
- Real-daemon admin call ~2 ms (an assertion's median is 2.1 ms), so FIFO stands (architect-cto's condition was <= 50 ms).

Carried:
- The awaited close (ruling R1 (b)) is architect-cto's job after the merge, with p2p-network-dev.
- The ipc.rs:3-5 module doc is j188 (mine, low).

**How to apply:** before touching admin opens in the human client, keep every open going through the one AdminBudget. A new caller that holds one port while opening another under the same budget can deadlock at K. Don't claim the daemon-side count is bounded by the budget.

*Anchors: `crates/human/transport-client/src/admin_budget.rs::AdminBudget`, `apps/human-desktop/src/ipc.rs::facade_over_sides`, `tests/desktop-e2e/tests/admin_budget.rs::a_burst_through_the_budget_is_refused_less_than_without_it`*

*Observed 2026-12-02 (rust-ui-dev)*
