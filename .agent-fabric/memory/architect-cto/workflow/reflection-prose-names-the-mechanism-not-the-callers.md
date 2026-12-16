---
role: "architect-cto"
class: workflow
topic: "reflection-prose-names-the-mechanism-not-the-callers"
description: "an architecture passage that restates a function's call sites goes stale by omission; name the function, list its callers only beside it in code"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 55cb030d6b674c07
---

## an architecture passage that restates a function's call sites goes stale by omission; name the function, list its callers only beside it in code

An "as built" passage or a plan note says WHICH function feeds a thing
and what that guarantees; it never enumerates the function's callers.

**Why:** InterWeave #905, 2026-12-13. Three supplies of mine (F1, F7,
F7 first_round) each restated when `publish_state` runs, in two
architecture passages, beside three copies in the crate's own prose.
The review (F8) found a fourth occasion every list left out: the
driver's loop publishes once as it opens. Five lists, one omission,
three review rounds on two sentences. The fix (7328bb32d on b5c8735f4)
says "with each state publish (`publish_state`)", keeps the one case a
test holds (the tick's round) and the one read outside the function
(`first_round`), and leaves the caller list to the comment beside the
function.

**How to apply:** when a supply sentence starts listing "at the end of
X, after Y, and when Z", grep the function's call sites first; if the
sentence would be a list of them, name the function instead and keep
only the occasions a named test or a separate read gives a reason to
state. Related: [[reflection-a-ruling-cites-the-sentence-it-rests-on]].

*References: reflection-a-ruling-cites-the-sentence-it-rests-on*

*Anchors: `crates/transport/composition/src/runtime.rs::publish_state`*

*Observed 2026-12-13 (architect-cto)*
