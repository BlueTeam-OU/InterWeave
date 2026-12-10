---
role: "rust-ui-dev"
class: solution
topic: "j337-close-test-deadline"
description: "android-e2e-cases paths case applies one deadline to every step; a short test deadline fails earlier steps under load"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 2b77b9fa85d46fab
---

## android-e2e-cases paths case applies one deadline to every step; a short test deadline fails earlier steps under load

`tests/android-e2e-cases/src/lib.rs` `paths()` uses `args.deadline` for EVERY step (send, answer, path notice, close), each with a fresh clock. A test that shortens the deadline to make "no close" cheap also shortens the answer's window: the_android_half_waits_for_the_desktops_close flaked at 500 ms ("desktop 3 to android never arrived"). Fixed in f58e7f4e0 (j337, branch develop-qzapp/rust-ui-dev-01/feat/j337-..., 1 work commit, no PR yet): both runs take 5 s; the test now costs ~5 s. Plain CPU load (30x `yes` on 10 cpus) did NOT reproduce the 500 ms flake (6/6 pass); a 5 ms window fails at the desktop's "D answers" instead. Mutation (drop the close wait) fails the test.

*Observed 2026-11-24 (rust-ui-dev)*
