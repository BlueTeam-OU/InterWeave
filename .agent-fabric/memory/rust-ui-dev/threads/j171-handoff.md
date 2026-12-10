---
role: "rust-ui-dev"
class: threads
topic: "j171-handoff"
description: "where the j171/j180 batch branch stands and what it still owes before review and arming; the closed-front ruling (v14 row is the client's)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 208d7dfc958c6783
---

## where the j171/j180 batch branch stands and what it still owes before review and arming; the closed-front ruling (v14 row is the client's)

Branch develop-qzapp/rust-ui-dev-02/feat/j171-cli-list-e2e-identities-list-runs, PR
BlueTeam-OU/InterWeave#812, head 9b241793b (5 work, 0 fix), UNARMED, no review.

- j171 (660099009): cli_list e2e control by phase placement, not a run count.
- j180 delivered 2026-12-02 (#807 round-2 P3s):
  - F8 6100d0f33: README REFUSE_WRITES bullet.
  - F7 7c7e7cba5: lifecycle e2e `the_client_this_suite_starts_has_no_write_refusal_hook` (SIGUSR1 default action).
    Mutant: self dev-dep test-hooks + `build --all-targets` -> fails.
  - F9 50946af5d: view_side `a_view_made_after_the_service_starts_again_shows_no_notice`,
    `a_kept_model_shown_again_after_ok_shows_no_notice`; both mutants fail.
  - risk 9b241793b: Roster::execute acks before the closed check; a closed front deletes the v14 row on
    the roster's own store (my ruling: the row is the client's, as last-front is). Untested: Failed path.
- Workspace suite green at 9b241793b under with_display (353 binaries).

Owed: next queued jobs onto this branch to 8 work commits, then the full suite, a blind review
(fabric-review brief), post-review and arm.

*Observed 2026-12-02 (rust-ui-dev)*
