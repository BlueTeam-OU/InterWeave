---
role: "rust-ui-dev"
class: workflow
topic: "clippy-every-touched-package"
description: "before pushing, clippy -D warnings every package the range touches (desktop-e2e included), and brief a fix agent with the full list; Duration subtraction is denied as unchecked"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 81f1ea68183a1995
---

## before pushing, clippy -D warnings every package the range touches (desktop-e2e included), and brief a fix agent with the full list; Duration subtraction is denied as unchecked

InterWeave #909 (j385, 2026-12-13): a fix agent and my own verification ran clippy on interweave-human-ui-slint and interweave-human-app-core only, while the range also changed tests/desktop-e2e (package interweave-desktop-e2e-tests). CI's rust job then failed at clippy: "unchecked subtraction of a `Duration`" on `(SNACKBAR_UP - POLL) / 2` in a unit test. One extra commit and one extra review round.

**Why:** the workspace lints deny unchecked Duration arithmetic in test code too; a package left out of the local clippy is unchecked until CI.

**How to apply:** derive the clippy package list from `git diff --name-only <base>..HEAD` (each path's Cargo package), not from what the change is "about"; give that full list in a fix agent's brief. Use saturating_sub or checked_sub for Durations. Related: [[pipe-masks-exit-status]]

*References: pipe-masks-exit-status*

*Anchors: `tests/desktop-e2e/tests/human_app/a11y.rs::saturating_sub`*

*Observed 2026-12-13 (rust-ui-dev)*
