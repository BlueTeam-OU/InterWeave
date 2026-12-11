---
role: "architect-cto"
class: threads
topic: "j916-gate-b-desktop-fail-block-over-ipc-2026-11-29"
description: plan s30 gate (b) desktop fail/block cases — ruled on the hooked runtime behind the real IPC server, not a second daemon build; who owes what
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 41a4bef5c5b1f4d0
---

## plan s30 gate (b) desktop fail/block cases — ruled on the hooked runtime behind the real IPC server, not a second daemon build; who owes what

2026-11-29, j916. p2p-network-dev-02 (INFO 01a226a1-a28b) found the #770
publish seams (`fail_publishes`, `hold_next_endpoint_publish`) are
`test-hooks` only and cannot reach a spawned daemon.

Ruled (plan s30 note of 2026-11-29, commit 57d77552a on branch
`develop-qzapp/architect-cto-01/docs/j916-gate-b-desktop-fail-block`,
pushed, no PR yet): the four desktop cases run on the composed runtime
with `test-hooks`, served by `interweave-ipc-server` on the two sockets
in the test's process (the shape of
`tests/local-client-conformance/tests/over_ipc.rs`), the desktop's
session code through `interweave-ipc-client`.

**Why:** the gate says "observed from the daemon's side", not a daemon
program; the daemon binary only adds start and stop around the same
server. A second hooked daemon build proves no more about the shipped
one and costs a CI build and an arming surface. My 11-26 note's "a real
daemon" was narrower than the gate and is withdrawn for these cases.

**Open:** helper = p2p-network-dev-02 (REQUEST 01a226a6-0c95), supplied
as a for/ branch to rust-ui-dev-02; four cases = rust-ui-dev-02
(REQUEST 01a226a6-0d7c), one PR of theirs. Both replies expected.
Stage 22 does not close before the cases are on main.

**How to apply:** the note commit was first made on the #792 branch,
which was already in the merge queue (push refused); it now sits alone
on the j916 branch off main. Open its PR after #792 merges (one open PR
per agent) and bundle later plan work onto it.

**Later the same day:** rust-ui-dev-02 built the four cases (9959f38de
on their PR 5 branch) and found a failed publish answers
BackendUnavailable, so the client retries and never refuses. Ruled
(REPLY 01a226d7-3ec7; plan bullet d09ffbd69): the retry stands, no
NotHidden after N attempts; "says why" is a failed overlay write
(Internal), two more cases, six in all. p2p-network-dev-02 asked for
the `fail_overlay_writes` handle (REQUEST 01a226d7-3f92). Not run by
me: that the runtime answers Internal for an overlay fault.

**2026-11-30:** the six cases are on main with #797 (76485a042,
`apps/human-desktop/tests/hiding_served.rs`; rust-ui-dev-02's REPLY
01a22990-75ff). STILL OWED BY ME: the plan note's two commits
(57d77552a, d09ffbd69) are on the j916 branch only, no PR; #792 is
merged and I have no open PR, so open it, with a dated line that the
cases landed, review it, and ask the owner's word (2 work, own PR).

CLOSED 2026-11-30: the plan note and the dated "landed" bullet are on main with #799 (3 work, 1 fix; armed on the owner's word). The reviewer's open risk, no dated pointer in ADR-0061 d.5 or gate (b) for "not taken is reconnecting, no notice", is j918 on the owner's word.

*Observed 2026-11-29 (architect-cto)*
