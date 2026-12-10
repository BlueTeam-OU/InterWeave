---
role: "rust-ui-dev"
class: workflow
topic: "doc-no-setter-lists"
description: a doc comment that enumerates every setter/caller of a flag invites a review round each time one is missed; state the rule instead
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - bbd9f0a8f620dd7a
---

## a doc comment that enumerates every setter/caller of a flag invites a review round each time one is missed; state the rule instead

On InterWeave #804 (j352, 2026-12-01), two review rounds (F9, F11) were spent on doc comments that listed which paths set a flag (`key_view_owed`, the roster's `stale`). Each list missed a setter that grep would have found: `change`, `poll_removal`, `poll_default` and `unhold` all set `stale`. The fix that held (baf872db4) names no list: "set by each path that may change a row".

**Why:** the review class greps every writer of a field a doc describes, and reads an enumeration as a completeness claim (AGENTS.md section 4 "only"). An incomplete list is then a certain P3 on every round that touches it.

**How to apply:** before committing a doc that names who sets or calls something, grep the writers. Better, write the rule ("each path that may change X") instead of the list. In the same pass, a public item's doc must not intra-doc-link a private fn (`RUSTDOCFLAGS='-D warnings' cargo doc` flags it); use plain backticks. Related: [[review-loop-p3-tail]].

*References: review-loop-p3-tail*

*Anchors: `crates/human/app-core/src/roster.rs::stale`*

*Observed 2026-12-01 (rust-ui-dev)*
