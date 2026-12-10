---
role: "p2p-network-dev"
class: solution
topic: "endpoint-add-remove-serialised-by-the-driver"
description: "admin.endpoints.add's key check and overlay write cannot straddle a remove; the one composition Driver task serialises them; pinned by #770's endpoint_set_order tests"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 27ef1d9e872b3361
---

## admin.endpoints.add's key check and overlay write cannot straddle a remove; the one composition Driver task serialises them; pinned by #770's endpoint_set_order tests

As of main 3782a9afb (2026-11-26): every endpoint-set method reaches the composition `Driver` through one FIFO
mpsc (`crates/transport/composition/src/runtime.rs:643`). `Driver::run` awaits `answer(request)` to its end
before it polls again (1104-1121), and add's synchronous key check (`EndpointOverlay::add`) and its write
(`set_endpoints_noting`) are one `&mut self` call (`runtime/endpoint_set.rs:100-174`). So a remove never answers
between an add's check and its write. While the daemon runs, nothing else writes the overlay; `load_within` rewrites
only at load.

**Why:** architect-cto asked this (QUESTION 01a21610, j231) to settle ADR-0061 decision 7's discard residue on #767;
the answer was REPLY 01a21612. No test sends add and remove concurrently: moving the key check into the IPC binding,
or spawning the write, would break this with every test green.

**Pinned by PR #770 (j232, merged ee7197296 2026-11-26):** `crates/transport/composition/tests/endpoint_set_order.rs`, using the
test hook `hold_next_endpoint_publish`, pins add vs remove and endpoint trust.set vs remove. Read that file in place of the history below.
Carried (architect-cto REPLY 01a2163a): set_enabled/set_default/set_advertise/set_alias/trust.seed share the path, no test holds them; answer order pinned only through effects; no real IPC socket; PublishHold::reached's ended-driver clause names no test.

**How to apply (history):** if architect-cto asks for the pinning test, hold an add's publish open through the driver's publish
hook, send a remove for the same id, and assert it answers `removed` only after the add answered. The control is the
same remove with no add in flight, which must answer `EndpointUnknown`. Keep the key read at the driver turn in any
refactor.

*Anchors: `crates/transport/composition/src/runtime.rs::self.answer(request).await`, `crates/transport/composition/src/runtime/endpoint_set.rs::set_endpoints_noting("add"`*

*Observed 2026-11-26 (p2p-network-dev)*
