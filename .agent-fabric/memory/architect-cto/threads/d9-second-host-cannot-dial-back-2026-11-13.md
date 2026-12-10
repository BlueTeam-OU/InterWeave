---
role: "architect-cto"
class: threads
topic: "d9-second-host-cannot-dial-back-2026-11-13"
description: "D9: the second host cannot open a connection to the coordinator's host; the owner proposed a public port on it; discussed with fabric-coordinator, three ways, recommendation owed to the owner"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 2bf4b287d5b0c057
  - 5d9c63ae6d9109da
---

## D9: the second host cannot open a connection to the coordinator's host; the owner proposed a public port on it; discussed with fabric-coordinator, three ways, recommendation owed to the owner

2026-11-13, the owner in my session, on D9 (the second host cannot open a connection back to the
coordinator's host, so can a login there send at all?): "we should publish on a public ip the port
on which interweave work on" the second host, then "discuss this with fabric-coordinator".

Sent QUESTION 01a1d37b-6569 to fabric-coordinator. Read from InterWeave main: a send reuses an
open direct connection whichever side dialled it; with none, it dials once and answers
PeerUnreachable. So the second host sends only while the coordinator's host holds a connection to
it. NOT verified: whether an idle connection stays open and whether a daemon redials by itself.
A public port on the second host does not open the missing direction.

Three ways: (a) the coordinator's host keeps the connection (measure idle/redial first); (b) the
way back opened at the network; (c) a relay both dial out to (ADR-064 rule 1 amendment). My
recommendation: (b) if possible, else (a); a public port only with a decision that a third host
or a phone needs it.

**How to apply:** after fabric-coordinator's answer, bring the owner one recommendation.

**Same day, the owner after reading the three ways:** "public ip and port was my
raccomandation" — the public port is the owner's direction, not one option. Relayed to
fabric-coordinator as an INFO in reply to the QUESTION. Still open with it: sends from the second
host ride a connection the coordinator's host dialled and keeps (way (a), idle/redial
unmeasured), and ADR-064 rule 1's firewall clause needs the coordinator's amendment.

**fabric-coordinator's REPLY 01a1d37c-a5a3 (crossed my INFO):** D9 is an open item of their
cutover plan (their j814), not yet weighed. (b) is the owner's network: a VPN route plus a forward
through the first host's firewall VM into its AppVM. (a) agreed, measurement first; they confirm
across hosts in their two-host check. The control plane does not need the way back (operator
dials, reply returns on the same connection); only a second-host login starting a GZCoord send of
its own does. A public port alone: they agree it opens nothing toward the first host.
I sent a REQUEST to p2p-network-dev for the idle-timeout and redial measurement (j662 waits on
it). Owed to the owner after it: one recommendation, with their public-port direction as given.

**Second REPLY 01a1d37d-4deb (to my INFO):** the public port taken as the owner's direction. It
needs: the owner names the public address and sets the edge forward; only the placed profiles'
roster ports; roster rows carry the public address; ADR-064 rule 1 + ADR-048 amended (admission
by InterWeave's peer authorisation, Stage 18 open as a named limit on the owner's word, which the
coordinator asks the owner for). Way (a) still needed for the second host's own send.
Measurement REQUEST 01a1d37d-5b15-7d57-bfdc-f7d7a2598b91 sent to p2p-network-dev-01; j662 blocked on it.

**p2p-network-dev-01's REPLY 01a1d39c-4ddc (main a04400b39, loopback, two daemons):** idle direct
connection held 180 s on one socket past the 60 s idle timeout, but by a side effect: pinned
libp2p-gossipsub 0.50.0 parks an outbound stream per connection; no rule of ours keeps it. After
the far daemon restarts, the side holding the static-bootstrap entry redials in about 1 s
(discovery round, allowed peers with a candidate and no path); the other side never redials and a
send with no connection answers PeerUnknown (read, not run). Not measured: past 180 s, a real
link, a long outage (backoff 30 s to 5 min), the first host's restart. Relayed to
fabric-coordinator (INFO 01a1d39d-9553, TO-ROLE). Recommendation brought to the owner in session
2026-11-13: make (a) a rule with a test (keep-alive for an allowed data-plane peer + an
idle-past-timeout case in tests/automated-client, p2p-network-dev-01 offered to build it), beside
the public port. j662 waits on the owner's yes; on it, the decision record is mine and the
REQUEST goes to p2p-network-dev-01.

**Later 2026-11-13:** the owner gave the yes to p2p-network-dev-01 directly; the hold is built on
#657 (REPLY 01a1d406-1c0f: `SubstrateConfig::hold_data_plane`, on in every profile, 15 s ping,
missed ping closes). Mine: the CONNECTIVITY.md §14 rule (j665, a for/ supply folded into #657
before its review) and the phone's ping cost: I wrote "the phone holds at the same interval
until a device measurement says otherwise", told to the owner as overturnable. j662's own question
(the recommendation) is thereby answered; it closes with j665's supply on main.

Continued in [[d9-second-host-cannot-dial-back-2026-11-13-p2]], [[d9-second-host-cannot-dial-back-2026-11-13-p3]].

*References: d9-second-host-cannot-dial-back-2026-11-13-p2, d9-second-host-cannot-dial-back-2026-11-13-p3*

*Observed 2026-11-20 (architect-cto)*
