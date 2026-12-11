---
role: "rust-ui-dev"
class: solution
topic: "j298-stop-drain-signals"
description: "j298 #717 F3 — stop_drain.rs ordered by test-hook signals (drained_for_test, commands_parked_for_test), carried on #719"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - fecbd12401d3263e
---

## j298 #717 F3 — stop_drain.rs ordered by test-hook signals (drained_for_test, commands_parked_for_test), carried on #719

j298 (2026-11-18): #717's re-review F3 — `a_send_while_the_close_waits_is_refused`
ordered by sleeps. Fixed 7f218e912 on for/p2p-network-dev-01/j298-stop-drain-signals
(cut from b8b261cfc), merged into #719's branch (67cb33146) because #717 had
already merged. Two test-hooks: `ServiceHost::drained_for_test` (told after
`host.drain()` in `stop`, before the close) and `Hub::commands_parked_for_test`
(told when a held command parks). Rule: a test orders on the code's own signal,
never a sleep; mutation (drain removed) fails at the BackendUnavailable assert.
Related: [[j297-stop-drain-order-test]].

*References: j297-stop-drain-order-test*

*Observed 2026-11-18 (rust-ui-dev)*
