---
role: "p2p-network-dev"
class: solution
topic: "solution-served-runtime-drives-runtime-seams-over-ipc"
description: "To exercise the runtime's test seams (fail a publish, hold a publish, fail an overlay write) from a client e2e over the real IPC sockets, use tests/support e2e::served (feature served-runtime); the daemon binary never carries test-hooks…"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - c4678c65d249c8f3
---

## To exercise the runtime's test seams (fail a publish, hold a publish, fail an overlay write) from a client e2e over the real IPC sockets, use tests/support e2e::served (feature served-runtime); the daemon binary never carries test-hooks, and the helper already bounds every await

The seams `fail_publishes`, `hold_next_endpoint_publish` and
`fail_overlay_writes` on ComposedRuntime exist only under the composition's
`test-hooks` feature. apps/transport-daemon takes that feature as a
dev-dependency only, and tools/checks/check_shipped_test_hooks.sh keeps it
out of the release graphs. So no e2e that spawns the daemon binary can reach
them. A test-only daemon build was proposed and rejected (architect-cto
01a226a6): a second binary proves nothing more about the shipped one, and it
adds an arming surface.

The supported route is `tests/support` `e2e::served::ServedRuntime`, behind
the opt-in feature `served-runtime`. It runs the daemon's start order on a
Home's profile inside the test process and serves it through
interweave-ipc-server on the Home's data and admin sockets. So the client's
own session code (Home::binding()) talks to it unchanged. `start(&Home)`
again on the same home is a restart: the same key and the same overlays.
`lease_held`/`advertised` read the runtime's own in-process leases() row,
and they answer DURING a publish hold.

For the directory half, use `TrustedQuerier` (same module). It is a second
composed runtime that the served home allows, connected over loopback TCP.
Each `list()` builds a fresh runtime, so the answer never comes from a
directory cache, and an error stays Err, never an empty list.

Measured answers that cases rely on: a failed publish is answered
BackendUnavailable (the client retries it). A failed overlay write is
answered Internal for both OverlayFault::BeforeRename and AfterRename, and
the authored value stays in force.

**How to apply:** for a client-visible case of a runtime fault, build on
ServedRuntime. Do not add a test-hooks daemon build or an admin switch. Do
not wrap its calls in your own timeout: every await inside it goes through
one funnel bounded by e2e::PATIENCE, which panics naming the step. A new
seam is added to that helper through the same funnel, with a no-fault
control and a mutation that drops the forward. Not verified: what a restart
composes after an AfterRename fault left its overlay on disk.
Related: [[domain-a-bound-socket-is-not-a-serving-daemon]],
[[solution-a-directory-negative-holds-every-other-conjunct]].

*References: domain-a-bound-socket-is-not-a-serving-daemon, solution-a-directory-negative-holds-every-other-conjunct*

*Anchors: `tests/support/src/e2e/served.rs::ServedRuntime`, `tests/support/src/e2e/served.rs::TrustedQuerier`, `tools/checks/check_shipped_test_hooks.sh::test-hooks`*

*Observed 2026-12-07 (p2p-network-dev)*
