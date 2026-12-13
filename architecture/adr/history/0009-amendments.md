# ADR-0009 — amendment history

### Amendment 2026-12-13 — The Kademlia block of the status read is built and held by tests

The amendment of 2026-12-11 moved the driver's bounded state from a
port command to the runtime's status read, and the body then said
"That is the design, owed by the code: when the amendment was written
the status read carried one Kademlia value, the count of dropped record
writes, and no test held the block". Both halves stopped being true
when the block was built (p2p-network-dev's j170).

The status read answers the seven fields from the Swarm task, absent
with Kademlia off and present in client and in server mode with it on.
`crates/transport/libp2p/tests/kademlia_status.rs` holds that, the
routing-peer and non-empty-bucket counts following the peers that
join, and the active queries and held behaviour dials read while in
flight and at zero once settled. The admin socket serves the block as
`admin.status`'s `kademlia` member from IPC 3.1 and omits it at 3.0
(`ipc/admin-status` 1.5.0, `LOCAL-IPC.md` A 2026-12-13): the
composition case
`the_admin_status_carries_the_kademlia_block_at_three_one` holds the
whole way from the runtime to the socket, and
`the_kademlia_block_is_served_at_three_one_only` (`ipc-protocol`) and
`a_status_carries_the_kademlia_block_at_three_one_only` (`ipc-server`)
the two minors.

The body now states the block as built and names the cases. The note
of 2026-12-11 below is left as written: it says what was true when it
was written, and says so.

This discharges one of the things that note put before ADR-0034 rule
7's gate. It does not put the gate as passable, which stays the
owner's decision (plan §22, note of 2026-12-13).

Why this is an amendment: no decision and no rule moved. A reader who
followed the old text would have built what is now built.

### Amendment 2026-12-11 — The bounded driver state is answered by the runtime's status read, not a port command

The implementation implications said "`KadCommand::Snapshot` has a
defined bounded response for diagnostics/testing", and
`kademlia-integration.md` §3 gave it a request id and made a missing
response within the local control deadline a driver-health failure. The
census of ADR-0034 rule 7's evidence (plan §22, note of 2026-12-11)
found no such command in `kademlia-control-api` or the driver, and one
Kademlia value on the status surface, the count of dropped record
writes.

The command was written before the runtime had a status surface.
Stage 12 built one (plan §15), answered by the Swarm task from the
state it owns, and the Swarm task is what owns `kad::Behaviour`: a
second request-and-response path on the provider's port would read the
same state through the same task. So the state is owed where an
operator already reads, as a Kademlia block of the status read, with
the seven fields `SnapshotResult` named and the same bound (scalars and
fixed-width tags, which SPIKE-003 showed each field to be).

The deadline clause went with the command. The driver has no life apart
from the Swarm task, so a snapshot that did not answer was the
runtime's failure and not Kademlia's alone; the provider's health
keeps the signals it has (query results and failures on the port).

The block was not on the status surface when this note was written: it
is owed by the code before rule 7's gate can be put as passable,
because a default-on DHT whose mode and routing population an operator
cannot read is not "part of ordinary operational testing and
observability" (ADR-0034, Consequences).

Why this is an amendment and not a superseding record: the twelve
numbered decisions are untouched, and what the withdrawn sentence was
for is kept, the same seven fields under the same bound; what changed
is the carrier, in the implementation implications. The census found
no code built from the old sentence, so no implementation that followed
it exists to be made wrong; a reader who would have built the command
is sent by the body to the status read instead.
