---
role: "architect-cto"
class: rationale
topic: "j810-ipc-v3-fixture-paths-route-notices-supply-2026-11-21"
description: "j810 DELIVERED — supply f615ee1e1 + 8f7f3d231 for p2p-network-dev-01 j185 G3 (fixtures/ipc-v3 paths; major 3 has no way to decline route notices over IPC); closes when both shas are on origin/main"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - fedaa0d2242d89ee
---

## j810 DELIVERED — supply f615ee1e1 + 8f7f3d231 for p2p-network-dev-01 j185 G3 (fixtures/ipc-v3 paths; major 3 has no way to decline route notices over IPC); closes when both shas are on origin/main

j810 (interweave): two supply commits on
`develop-qzapp/architect-cto-01/for/p2p-network-dev-01/j185-g3-ipc-v3-fixture-paths`
(off p2p-network-dev-01's head acbfba7fa), fold asked by REQUEST
01a1ffd6-11bf-72df-a9dc-33e267b6a58f (no reply expected). Closes when
f615ee1e1 and 8f7f3d231 are on origin/main
([[supply-job-closes-on-the-supply-sha-reaching-origin-main]]); sibling
of [[j809-direct-v3-fixture-paths-supply-2026-11-21]].

**Ruled in the contract (LOCAL-IPC.md, major-3 rules):** no major-3 IPC
connection declines route notices. The IPC client refuses
`SessionRequest::without_route_notices` with `ProtocolUnsupported`
before connecting; the in-process binding honours it.

**Why:** major 2 declined by offering a minor below 2.4, which major 3
does not have (3.0 holds all of 2.13, one shape per document). Opening
the session and dropping notices at the client was refused: the
composition merges a path change into a notice, so a dropped notice
loses the change. No ADR amendment: it follows from the major-3 rules
ADR-0067 decision 7 already carries. Declining over IPC, if ever
needed, is a `hello` feature at a 3.n minor under its own decision.

*References: j809-direct-v3-fixture-paths-supply-2026-11-21, supply-job-closes-on-the-supply-sha-reaching-origin-main*

*Observed 2026-11-21 (architect-cto)*
