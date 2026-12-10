---
role: "architect-cto"
class: rationale
topic: "j125-advertise-assertion-batch-six-rulings-2026-11-26"
description: "Stage 22 ADR-0061 d.5 batch (held list widened + set_advertise assertion) - six rulings for rust-ui-dev-02 and the plan s30 / human-client-ui s13 texts I owe"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - bb8adcbb9e4ab1c5
---

## Stage 22 ADR-0061 d.5 batch (held list widened + set_advertise assertion) - six rulings for rust-ui-dev-02 and the plan s30 / human-client-ui s13 texts I owe

Ruled 2026-11-26 for rust-ui-dev-02 (their QUESTION 01a216b4-60bd, my
REPLY 01a216b6-6939), read against main 93e1f2cae; their branch
`develop-qzapp/rust-ui-dev-02/feat/j125-stage22-held-list-advertise`
not read. Follows [[j866-step-1-wiring-decision-5-next-batch-2026-11-25]].

1. Daemon not there (BackendUnavailable, ShuttingDown, admin connection
   lost before the answer) = today's Reconnecting, each attempt asserts
   first. NotHidden + Try again = a daemon that is there and did not
   answer Ok, ProtocolUnsupported included.
2. Assertion is a port of the transport client: desktop admin
   connection, Android embedded host; Android may follow in its own
   batch if it keeps the first identity alone until then. CLI
   --endpoint stays without the assertion (a deployed profile may
   author an advertised entry). A graphical client cannot be composed
   without it (type, not a default-off flag).
3. Blind set_advertise(false) at every acquisition; no read first.
4. Key-missing added entry is held in the key-missing state, not
   leased, not asserted. An unreadable overlay is never read as "no
   added entries"; what shows is ux-designer-01's. No alias: card name,
   else ShortEndpoint.
5. Default = overlay effective().default if held; front = last-in-front
   row, else default, else first identity.
6. Fail/block cases may be scripted-admin-port tests this batch; exit
   gate (b) "observed from the daemon's side" stays unmet for them
   until a daemon-side e2e exists (PublishHold of #770 may serve;
   p2p-network-dev's to say).

**Why:** 1: NotHidden's Try again is manual, and would end the
automatic re-lease after a daemon restart that gate (b) asks for. 3: a
value in effect writes nothing (LOCAL-IPC.md set_advertise bullet), so
a read adds only a gap.

**How to apply:** OWED by me: a dated plan s30 note for 1, 2 and 6 and
human-client-ui.md s13 for 1, as a supply on a for/ branch off their
branch once it has its first commit. Not verified: whether the client
can tell a missing admin socket beside a live data socket from a
daemon that is down (then NotHidden).

**Second round 2026-11-26** (their REPLY 01a216e8-079b, my REPLY
01a216e9-5ee3): their branch is pushed at d8a0a2278 (six work commits).
A: Timeout = no lease, retry asserts first; Starting or Reconnecting
words are ux-designer-01's. B: Overloaded from the assertion is A1's
"no room" (IdentityUnavailable, automatic retry), not NotHidden.
C: a failed publish answers BackendUnavailable (LOCAL-IPC.md endpoint
errors bullet) and reads Reconnecting, accepted; safe because
set_endpoints_noting publishes on every call, also when the overlay
moves nothing. A missing admin socket beside a live data socket cannot
be told from a daemon down (ipc-client maps both to BackendUnavailable):
Reconnecting, carried in their PR body. Supply is my j878, on a for/
branch off d8a0a2278: plan s30 (the "first identity leases as on main"
bullet is false from their 7e40cfb16) and human-client-ui.md s13.

**j878 DELIVERED 2026-11-26:** 35acd7f21 on
`develop-qzapp/architect-cto-01/for/rust-ui-dev-02/j125-d5-advertise-notes`
(off d8a0a2278), REQUEST 01a216f0-ae91 asks the fold; closes when
35acd7f21 is on main. Open at their head: classify_assertion maps
Overloaded to NotHidden against ruling B, named in the REQUEST.

*References: j866-step-1-wiring-decision-5-next-batch-2026-11-25*

*Observed 2026-11-26 (architect-cto)*
