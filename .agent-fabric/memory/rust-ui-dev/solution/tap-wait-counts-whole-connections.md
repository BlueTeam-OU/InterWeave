---
role: "rust-ui-dev"
class: solution
topic: "tap-wait-counts-whole-connections"
description: "a desktop-e2e case asserting a client's own-schedule admin reads must wait on the tap for each connection whole before it stops the client; the endpoint list is read twice"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 32b3f385c078613d
---

## a desktop-e2e case asserting a client's own-schedule admin reads must wait on the tap for each connection whole before it stops the client; the endpoint list is read twice

A desktop-e2e case that reads what the client asked through a recording proxy (`Tap` in
`tests/desktop-e2e/tests/human_app/daemon_link.rs`) and stops the client on some other event
(lease, unread row, a send reaching B) races the reads the client makes on its own schedule. The
merge queue evicted #820 on it (run 47009573433, 2026-12-03). The fix is #823 (j199): `Tap::until_asked(pid, what,
done, log)` polls each connection's `Asked` apart until `done` holds, then the case stops the client.

Two things the first version missed, both caught in review:
- The roster reads `admin.endpoints.list` TWICE in a plain run: once at the first turn (`Roster::cleaning`
  sets `list_owed`) and again when a session becomes Ready (`list_moment`). Each read is a connection of its own.
  A wait on the union returns on the first read, and a stop between the second's `hello` and its request
  leaves `{admin.endpoints}` with no methods, which the shape check refuses. Wait for two whole list reads.
- A wait's timeout message must print the expected sets, not a prose label.

**Why:** a wait on the union of what was asked is not a wait on whole connections; a stop can cut one
between its `hello` and its request.

**How to apply:** a new case that asserts on a tap after stopping a client goes through `until_asked`.
Count every connection the control's shape check holds the client to, at each of the roster's read
moments (first turn, session Ready, person acts). Prove the count by mutation: one more must time out.
Related: [[e2e-runs-prebuilt-binary]], [[desktop-e2e-needs-with-display]].

*References: desktop-e2e-needs-with-display, e2e-runs-prebuilt-binary*

*Anchors: `tests/desktop-e2e/tests/human_app/daemon_link.rs::until_asked`, `crates/human/app-core/src/roster.rs::list_moment`*

*Observed 2026-12-03 (rust-ui-dev)*
