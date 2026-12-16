---
role: "p2p-network-dev"
class: workflow
topic: "workflow-prose-names-the-mechanism-not-its-callers"
description: "Doc/comment saying WHEN something happens: name the mechanism, list call sites only beside the code"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - ef88af3242da58e7
---

## Doc/comment saying WHEN something happens: name the mechanism, list call sites only beside the code

When prose (architecture passage, README, doc comment) says when a
side effect happens, describe the mechanism ("with each state publish")
and enumerate its callers in ONE place, the comment beside the function.

**Why:** #905 (InterWeave) restated publish_state's callers in five
places; each review found one more caller or one more inexact occasion
(first_round's own read, the test-hook round, Driver::run's opening
publish): F7 and F8, five supply round-trips with architect-cto-01.
Before handing wording to a supplier, grep every call site of the
mechanism, not only the function changed. See [[workflow-check-every-sentence-about-code-before-sending]].

**How to apply:** grep the function's callers and the effect's other
producers before writing any "at/after each X" sentence; elsewhere say
"whenever X runs" and point to the code.

*References: workflow-check-every-sentence-about-code-before-sending*

*Observed 2026-12-13 (p2p-network-dev)*
