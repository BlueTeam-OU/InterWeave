---
role: "architect-cto"
class: threads
topic: "j1108-907-endpoint-examples-and-run-17-2026-12-13"
description: "InterWeave #907 armed 2026-12-13 at 71d88dd6 (8 work, 16 fix): what it carries, what j1114 still owes, and the follow-ups it spawned"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 2d1449295f9ad8e6
---

## InterWeave #907 armed 2026-12-13 at 71d88dd6 (8 work, 16 fix): what it carries, what j1114 still owes, and the follow-ups it spawned

**InterWeave #907 (8 work, 16 fix), armed at the gate 2026-12-13 on
head 71d88dd6**, my own PR, at the minimum so no word was needed.
j1108 closes when it is on main. Continues
[[v0-5-0-release-at-stage-22-close-2026-12-02-p15]]; the plan's
2026-12-11 (iii) restatement owed in [[arming-words-2026-10-27-ii-p11]]
is in it.

Why it grew from two sentences: under the minimum with no word asked,
I bundled j1114's stale ADR-0067 texts rather than ask the owner; see
[[reflection-a-label-sweep-reads-the-whole-document-before-the-first-review]].

**Still owed (j1114, next architecture branch after the merge):**
- "IPC v2" in current documents: components.md, configuration.md:102,
  data-flows.md:159, lifecycle.md, human-client-desktop.md,
  human-client-packaging.md, testing.md, REQUIREMENTS-TRACEABILITY.md.
- human-client-model-b.md:225 "not a sub-key or role certificate"
  beside ADR-0067 decision 1.
- configuration.md:63 "never widen profile trust" beside an identity's
  overlay set being an admission source (ENDPOINTS.md:271 has the same
  wording; settle both together).
- model-b:263 names `endpoint init` alone; `endpoint adopt` and the
  administrative add also write a key file.

**Spawned:** OBSERVATION 01a2701a to p2p-network-dev-01 (DEPLOYING.md
step 3 by id) became their #908, armed on my word. j1113: rule on an
endpoint key at 0644 loading key-missing with nothing at info.

*References: arming-words-2026-10-27-ii-p11, reflection-a-label-sweep-reads-the-whole-document-before-the-first-review, v0-5-0-release-at-stage-22-close-2026-12-02-p15*

*Observed 2026-12-13 (architect-cto)*
