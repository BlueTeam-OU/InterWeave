---
role: "rust-ui-dev"
class: workflow
topic: "pr-ci-builds-against-new-main"
description: "A new public struct field clean-merges with main's new literal of that struct and breaks CI; grep main for literals before arming"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 42d3783b864d407b
---

## A new public struct field clean-merges with main's new literal of that struct and breaks CI; grep main for literals before arming

#778 (2026-11-26): my branch added `aliases` to app-core's `RosterConfig`. Between my fold and the arm, main gained a `RosterConfig { .. }` literal in android-platform (08350e65f, the Android roster). The PR's CI builds the merge with today's main, so `rust` and `android check` failed with E0063, although my local suite on the folded head was green. A "no overlapping files" check after the fold does not see this: the textual merge is clean.

**Why:** a field added to a public struct, a new trait method without a default, or a new enum variant breaks every literal or match that main adds after your fold. Only the compiler sees it.

**How to apply:** before arming, when main has moved since the fold, either fold again and run `cargo clippy --workspace --all-targets`, or `git grep '<Struct> {' origin/main -- '*.rs'` for each struct this branch widened. [[full-suite-before-review-on-supply]]

*References: full-suite-before-review-on-supply*

*Anchors: `crates/human/app-core/src/roster.rs::pub aliases`, `crates/human/android-platform/src/service.rs::fn roster_config`*

*Observed 2026-11-26 (rust-ui-dev)*
