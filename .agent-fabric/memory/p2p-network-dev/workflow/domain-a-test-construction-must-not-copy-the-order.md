---
role: "p2p-network-dev"
class: workflow
topic: "domain-a-test-construction-must-not-copy-the-order"
description: "A no-state-dir/test branch that re-implements a refusal order drifts from it; pass Option into the one function"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - c8fba68155d1a28c
---

## A no-state-dir/test branch that re-implements a refusal order drifts from it; pass Option into the one function

On #756 a `profile_paths: None` branch in the composition answered add refusals itself; three review rounds (F3, F4, F5,
then F6) each found it out of step with EndpointOverlay::add's order or doc.
**Why:** a second hand-written copy of an ordered check list agrees with the first only until either changes.
**How to apply:** when a test-only or degraded construction must answer what the real path answers, make the real function
take the missing input as Option and decide there (45414b4f4); never copy the order. Patch the class at the first finding.

*Observed 2026-11-25 (p2p-network-dev)*
