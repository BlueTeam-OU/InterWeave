---
role: "devex-tooling"
class: solution
topic: "namespace-step-list-by-file"
description: "ci.yml rust job's namespace-step comment lists FILES that enter a userns; a new test through netns.rs extends that line, not a new one"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - a35eadc668216244
---

## ci.yml rust job's namespace-step comment lists FILES that enter a userns; a new test through netns.rs extends that line, not a new one

The comment over the rust job's "Allow unprivileged user namespaces" step
in .github/workflows/ci.yml opens "Four files ..." and lists each file that
enters a user namespace. A new test that enters through
tests/support/src/e2e/netns.rs (e.g. security-local's in_capped_medium
test, PR 716 F2) is named on the netns.rs line, keeping the count true;
only a new file calling unshare itself is a new line. The probe step
below it covers each mount/network operation those callers perform.
Supplied as 63cefd93d (j350, 2026-11-18).

*Observed 2026-11-18 (devex-tooling)*
