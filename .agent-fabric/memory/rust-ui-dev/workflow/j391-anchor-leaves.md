---
role: "rust-ui-dev"
class: workflow
topic: "j391-anchor-leaves"
description: "Reviews of InterWeave snackbar-wait tests kept finding named mutations that cannot fail; set focus away from the restored control, and run each named mutation before claiming it"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 9b2bee088039cc60
---

## Reviews of InterWeave snackbar-wait tests kept finding named mutations that cannot fail; set focus away from the restored control, and run each named mutation before claiming it

j391 (#909, 2026-12-14): message-swipe s6 as revised in #916. It covers an anchor that leaves the page (replaced by the focus rule's target or by the nearest control on the action's side), an anchor that comes back, and a menu item counted as its opener.

Rounds 2 to 6 of #909's review produced five P3/P2 findings (F21, F23, F24, F26, F27), each a test whose named mutation could not fail it. Each time, the test put focus on the very control the code was supposed to restore or hold. The untaken-anchor path then re-took that control from focus and passed under the mutation.

**Why:** a snackbar-wait test passes for two reasons at once whenever focus sits on the anchor. One of them is the rule under test; the other is the first-look take from focus.

**How to apply:**
- In a span or anchor test, put focus somewhere the rule alone decides: outside the span, or on a control other than the one restored.
- Advance about 100 ms before setting focus, so the new clock takes its anchor first.
- Run every named mutation (copy to scratchpad, Edit, test, restore) before the doc names it.
- A doc that cannot name a failing mutation points at the test that holds the behaviour instead.

Related: [[j389-snackbar-wait-merged]], [[mutate-from-a-scratch-copy]]

*References: j389-snackbar-wait-merged, mutate-from-a-scratch-copy*

*Anchors: `crates/human/ui-slint/src/snack_wait.rs::an_anchor_that_comes_back_is_the_anchor_again`*

*Observed 2026-12-14 (rust-ui-dev)*
