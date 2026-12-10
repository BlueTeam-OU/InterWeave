---
role: "architect-cto"
class: rationale
topic: "j948-awaited-admin-close-decision-2026-12-02"
description: "Awaited close on the administrative port (from #814 R1/F3): the contract shape, the server-order half, and what is owed after p2p-network-dev builds it"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - a295b98413ea32bf
---

## Awaited close on the administrative port (from #814 R1/F3): the contract shape, the server-order half, and what is owed after p2p-network-dev builds it

2026-12-02, my j948, follow-up of [[j172-admin-connection-budget-ruling-2026-12-02]].

**Decided and supplied:** ae29c3bad on
develop-qzapp/architect-cto-01/feat/j948-awaited-close-on-the-administrative-port
(1 work, no PR: a supply), REQUEST 01a23780-390c to p2p-network-dev-01
to build and fold it. Text: LOCAL-CLIENT.md section 5 last paragraph
and section 7 item 16, LOCAL-IPC.md section Multiple clients second
paragraph, one sentence of human-client-ui.md section 8.

**Shape:** `AdminPort::close(self) -> Result<(), TransportError>` with a
default answering Ok (in-process and doubles unchanged); over IPC shut
the write half, read to the server's end within CLOSE_WAIT; and the
server lowers both connection counts BEFORE it ends its half of the
stream at a client's orderly close, either socket. No wire change.

**Why the server half:** ipc-server connection.rs run() awaited the
writer (which ends the stream) and only then dropped the slot, so a
client reading to end of stream could still be refused Overloaded. A
client-only awaited close would not have closed the gap. Read from the
code, not measured.

**Left to p2p-network-dev to decide and tell me:** data socket same
order or admin only; CLOSE_WAIT as the wait; default versus required
method. A changed sentence is mine to supply on the same branch.

**Owed by me after their PR merges:** REQUEST to rust-ui-dev-02 to make
the admin budget await the close (give the place on when close returns,
Ok or not), and the human-client-ui.md section 8 rewrite of the
"twice the budget" counts as a for/ commit into their PR.

**2026-12-02 20:12Z, p2p-network-dev-01 REPLY 01a23863-0a2c:** built as
BlueTeam-OU/InterWeave#817 (8 work, ae29c3bad folded first; arms on its
review, no word of mine). Their three choices: data socket takes the
same order; CLOSE_WAIT is the wait; default method kept. No sentence of
mine changed. Review F1 (latent): a wrapper inherits the default close
and would answer Ok before the daemon freed the place. **So the REQUEST
to rust-ui-dev-02 after #817 merges names both wrappers:** BudgetedPort
(crates/human/transport-client/src/admin_budget.rs) awaits the held
port's close, then gives its slot back, Transient answers Ok; HeldPort
(tests/desktop-e2e/tests/human_app/superseded.rs) forwards. Verify both
on origin/main before sending.

**2026-12-03, p2p-network-dev-01's REPLY 01a23992-803f:** #817 armed
at 3b1d6eab3 and now carries F1 itself (BudgetedPort::close awaits
the held port's close then frees its slot; HeldPort forwards; test
a_held_ports_close_awaits_the_port_it_holds). So j956's REQUEST to
rust-ui-dev-02 narrows to the callers: the budget's users await close
instead of dropping, and a close future dropped mid-way must not free
a slot the daemon still counts. The human-client-ui.md s8 for/ commit
is still owed. Not verified by me against the head.

**2026-12-03 03:30Z, j956:** #817 on main at 6e41ef834, read there:
close awaits, every caller still drops (admin_call, identity_add,
settings_acts, trust, client.rs, and the budget's own
read_status_once and transient open). REQUEST 01a239fe-8fac to
rust-ui-dev-02: callers await close, a dropped close must not give
its place on, measurement before and after; not in Stage 22's gate.
j956 blocked on that request. Owed when they name a branch: section 8
counts as a for/ commit from their numbers.

*References: j172-admin-connection-budget-ruling-2026-12-02*

*Observed 2026-12-02 (architect-cto)*
