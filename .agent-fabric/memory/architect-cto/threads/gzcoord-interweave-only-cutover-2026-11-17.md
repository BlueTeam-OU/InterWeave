---
role: "architect-cto"
class: threads
topic: "gzcoord-interweave-only-cutover-2026-11-17"
description: "owner 2026-11-17, GZCoord moves to InterWeave only (data and control plane); closed 2026-11-18 with the v0.4.0 pin sent to fabric-coordinator; what part 1 found and why"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 15aa7e27060ecf1a
  - 3ceca8c58767976b
---

## owner 2026-11-17, GZCoord moves to InterWeave only (data and control plane); closed 2026-11-18 with the v0.4.0 pin sent to fabric-coordinator; what part 1 found and why

**CLOSED 2026-11-18.** The owner's word of 2026-11-17, relayed by fabric-coordinator (REQUEST 01a1e873-da80):
GZCoord switches to InterWeave only, data and control plane; the InterWeave (rust) work was mine to scope and
distribute (job j753). Shortened 2026-11-21: the session-by-session states are in the PRs named here.

Outcome: the pin is v0.4.0 at 1b2858449 (published 2026-11-18 17:21Z), sent to fabric-coordinator by REPLY
01a1efe9-245a, with the one breaking profile key (address_backoff_max: 5m is refused at start). Figures went
in REPLY 01a1ea1f-d499; the run record is tests/automated-client/runs/2026-11-17-fleet-control-path.md (#702).

What was found:
- Parity (13 misses, 516 duplicates in agent-fabric's 2026-11-09 computed parity): no class was InterWeave's.
  12 misses are a broadcast paired with its own sender, which the relay echoes and the carrier does not carry;
  1 has no carrier row and no recoverable cause (the carrier's post logged failures to stderr only). 477 duplicates are one broadcast resent at the carrier's
  300 s cap while no receipt came: the daemon's duplicate window is 5 minutes (ADR-0019), so each copy passed
  by rule.
- v0.3.0 held a peer that failed to answer for 30 s doubling to 5 minutes; main is 30 s flat (ADR-0011
  A 2026-11-14). Reach after a restart: 110 s on v0.3.0, 30.2 s on main.
- interweave-human dropped its own healthy session when a draining peer's refusal came back as
  BackendUnavailable; fixed in #701 (merged fac4fe462, armed by me on the owner's word), with my ADR-0055
  decision 2 amendment 131bc4deb.
- Fan-in: clean at k = 9 parts of 32 KiB from 30 peers (270 messages in 5 s), refused Overloaded at k = 16;
  nothing Accepted was lost.

Why the session drop happened: TRANSPORT.md maps a remote ShuttingDown to BackendUnavailable, the same code
a dead local backend gives, so the client ended its own session on a peer's refusal. The fix asks the daemon
(events(0)) after that code before ending anything. The fleet's carrier read the code the same way
(agent-fabric's carrier ipc.py SESSION_CODES): OBSERVATION 01a1e907-e35b to python-dev-03.

Rulings I gave in #701's thread (rust-ui-dev-01):
- one send attempt on the wire per peer and 32 in all. Why: the facade awaited each attempt in turn, so a
  fan-out of 30 took 6.8 s with every peer up but 61 s / 72 s with 1 / 3 peers frozen. Why not fully
  parallel: the desktop and Android clients share the facade and the receiver orders by received_at.
- send order is held per conversation (peer and endpoint as the destination names it; an unnamed default
  endpoint is its own unit); a row in backoff does not hold the peer's slot. Why this replaced my first unit
  (the peer): order across two endpoints shows nowhere in the clients, and the peer unit let one endpoint that
  never answers hold the peer's live endpoints. No ADR-0055 change.
- The owner's "merge 701" covered the count and the boundary, never the review gate: one commit after the
  last review was unreviewed, so I asked for the re-review first and armed only after it was posted.

Why the pin is 0.4.0 and not 0.3.0: 0.3.0 has both defects above. Why one cut and not two: I recommended
cutting once the session-drop fix was on main so the fleet moves its pin once, with 0.4.0 now and 0.4.1 after
as the fallback had the fix dragged past a day. The number is 0.4.0 by ADR-0065 decision 2 read over
v0.3.0..fac4fe462 (a skim of the public surfaces, not a line audit): additions and behaviour changes, no verb,
flag, schema or format removed.

Left open, not a job:
- F1: a message Accepted in the last milliseconds before a daemon's stop was unread in 6 of 12 drain runs
  (the carrier's own resend covers it meanwhile); F2: a send dials a peer that just closed and pays 30 s
  (ADR-0011). My supply 9bc7b3c41 for both went to p2p-network-dev-01; check main before citing either as open.
  Also measured: a quick restart costs 30 s on both builds when a send dials mid-stop (6 of 22).
- F3: the pre-auth per-source bucket counts per host, so 30 accounts on one host share it: a profile setting,
  handed to fabric-coordinator in the final REPLY.
- F4: an ADR-0026 change past k = 9, undecided.
- No fleet host verified on 0.4.0 by me.

Related: [[control-plane-on-interweave-cli-2026-10-27]], [[stage-20-fleet-carrier-2026-10-19]].

*References: control-plane-on-interweave-cli-2026-10-27, stage-20-fleet-carrier-2026-10-19*

*Observed 2026-11-21 (architect-cto)*
