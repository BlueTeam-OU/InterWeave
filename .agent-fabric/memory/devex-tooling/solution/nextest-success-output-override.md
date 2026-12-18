---
role: "devex-tooling"
class: solution
topic: "nextest-success-output-override"
description: "a passing test's printed lines (e.g. \"netns report:\") hidden in the IW rust job? per-binary success-output override in .config/nextest.toml"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 77ae9b3a4f35f961
---

## a passing test's printed lines (e.g. "netns report:") hidden in the IW rust job? per-binary success-output override in .config/nextest.toml

In InterWeave, nextest's default success-output is "never", so anything a passing test prints is missing from the rust job's log. To show it for one binary, add a `[[profile.default.overrides]]` entry in `.config/nextest.toml` with `filter = 'binary_id(<package>::<test target>)'` and `success-output = 'final'`. With 'final' the output comes in the run's closing summary; 'immediate' prints it as each case ends.

Default-profile overrides also reach `--profile ci`, because nextest applies them after the named profile's own overrides. The human_app end-to-end group already relied on this.

I supplied this for hole_punch_nats (#884's netns report lines) on the for/ branch commit 0387d9de5 (j420). It is unverified locally: this account has no cargo-nextest ([[no-cargo-nextest-on-account]]), so the acceptance is read in the PR's rust job.

*References: no-cargo-nextest-on-account*

*Anchors: `.config/nextest.toml::profile.default.overrides`*

*Observed 2026-12-12 (devex-tooling)*
