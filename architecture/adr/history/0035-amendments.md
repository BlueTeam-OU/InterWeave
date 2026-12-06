# ADR-0035 — amendment history

### Amendment 2026-09-09 — Selection precedence binds relay only

The Decision's infrastructure-selection paragraph said, of relays and probe servers together:

> Identify-learned relay/probe candidates require explicit opt-in (`use_authorized_identify_* = true`), and static candidates have selection precedence until they cannot meet the configured target.

The opt-in half stands for both. The **selection-precedence** half is amended to bind relay only, because for AutoNAT it cannot be implemented and an unimplementable clause in an accepted decision is worse than none — the next reader takes it for a rule something enforces.

The standard-v1 AutoNAT v2 client chooses its probe server itself, uniformly at random among the connections this profile DIALLED whose remote advertised the dial-request protocol, and its entire configuration surface is a candidate ceiling and a probe interval. There is no hook to rank servers, prefer a source, or veto a pick. Nor can the outbound dial gate stand in for one: an AutoNAT probe is a request over an already-open connection, so the client emits no dial for the gate to judge. What is left that a profile can decide is **which servers it DIALS**, and that is what static configuration and `use_authorized_identify_servers` govern for AutoNAT under this amendment. The verb matters: the client installs its dial-request handler only in `handle_established_outbound_connection`, so an implementer who satisfied "connects to" by accepting those servers' inbound connections would have no eligible probe servers at all.

`transport/libp2p/AUTONAT.md` §3 was amended the same day and carries the measurement, the consequence a reader gives up (a data-plane peer this profile dialled that also advertises the server protocol becomes an eligible observer), and a related gap in §6 that this amendment does not settle.

This is a narrowing of scope rather than a reversal: the decision that configured infrastructure is preferred is unchanged, and unchanged in full for relay. A reader who followed the old sentence for relay is still right; one who followed it for AutoNAT was owed a rule that no shipped code could keep.

### Amendment 2026-11-29 — A relay server may serve an operator-declared address

The owner's word, 2026-11-29, given in fabric-coordinator's session and relayed by its REQUEST of that day. The question put to the owner was whether the fleet's publicly addressed second host (ADR-0055 decision 5c) should be able to relay for peers behind NAT, with three answers offered: defer, add a second public node, or lower the bar. The owner chose the third, whose text read: "Ask architect-cto for an ADR-0036/RELAY.md amendment so a single operator-declared public peer can be a relay, with the trust gap named." The record amended is this one and not ADR-0036: ADR-0036 decides who may be served, which does not change, and the rule that a served address needs outside evidence is this ADR's and `RELAY.md` §8's.

**What the bar was.** `RELAY.md` §8's rule of 2026-09-26: the relay server offered the hop protocol only while it held at least one verified direct address. Verified meant `VerifiedPublic`, which needs fresh success from the configured number of distinct authorized probe servers, two by default.

**Why a setting does not answer the word.** `required_distinct_successes` already admits 1, so the count is the operator's today. The count was not the obstacle at a single public node. As this amendment was written, two rules of `AUTONAT.md` stood in the way, both read from the text and neither run against that host. The client asks only a server on a connection this profile DIALLED (§3, Amendment 2026-09-09), and the only other fleet host was behind NAT and could not be dialled. The probe server dials back only to a candidate whose IP equals the observed source of the asking connection (§7), and whether that host's outbound traffic leaves from its forwarded public address had not been measured. A threshold of one therefore still needed a publicly reachable probe server, which is the second public node the owner did not choose.

**What changed.** The Decision gained the section "A relay server on an operator-declared address" with five rules, and Security implications a paragraph naming what the declaration does not give. The sentence "Configured or Identify-observed addresses alone do not count as verified-public evidence" stands unchanged: a declared address is served, not verified.

**Why an amendment.** A reader who followed the old text is not wrong anywhere it still applies: `VerifiedPublic`, the advertisement rule and every default are as they were, and a profile that declares nothing behaves as before. The change adds one opt-in source of a relay's served address.

**Not decided here.** That any host turns its relay server role on: the owner's word of 2026-11-28 for the second host covers a public listener only, and this amendment does not widen it. The profile key's name and bound, which enter `config.schema.yaml` with the code.

**Not built, not measured.** As written, no profile key existed and the hop gate asked for a verified address. The deferred public-VM row of SPIKE-004 phase B is the run that can measure a declared address behind a provider's forward: that a reservation carrying it is usable, and what a client sees when it is wrong.

### Amendment 2026-11-29 — The declared-address rule is built

p2p-network-dev built the section "A relay server on an operator-declared address" the same day it was decided (their commits up to b299d284f on #796), and the body's "not built" was restated.

**What the body now says that it did not.** The key's name, `transport.connectivity.relay.server.declared_addresses`, a list of at most four. Rule 1 gained what the build fixed about "a port this profile listens on": the port is compared with a configured listen address's port on the same transport and the IP is not, so a forward that changes the port cannot be declared, and a profile with no configured listen address cannot declare. Rule 2 gained where "status names the address as declared" is true: the administrative status's `relay_server` member, ruled for p2p-network-dev-01 (architect-cto's REPLY 01a226e1-0f4e), and no data-plane surface.

**The prior wording.** The section opened "not built and not measured as this is written (`transport/libp2p/RELAY.md` §8 records the gap)", and the first amendment's row ended "Decided, not built: no profile key exists yet, and the hop gate on `main` still asks for a verified address."

**One limit the build found, recorded in `RELAY.md` §8.** A connection that sits idle may go on advertising the protocol set of before a gate move until it is next polled. No grant lags with it: the gate is read at negotiation and again where the request arrives.

**Still not measured.** A declared address behind a real forward. The public-VM row of SPIKE-004 is that run, and as this was written the harness had no outside authorized AutoNAT server, so the run can show a usable reservation and cannot show a verified or a failure verdict on the forward; rule 4's withholding rests on its tests until one is placed.

### Amendment 2026-12-05 — Rule 2 measured on a real forward

p2p-network-dev ran SPIKE-004's public-VM row on 2026-12-05, on the owner's word of 2026-11-29 for it (#842, c70433c4d). The record is [`spikes/spike-004/public-vm/README.md`](../../../spikes/spike-004/public-vm/README.md) with its transcripts; this note says what the section may now claim from it and nothing the record does not show. No rule changed.

**The prior wording.** The section's first sentence ended "not measured on a real forward as this is written", and the row of 2026-11-29 for the build ended "Still not measured on a real forward." Both were true until this run. That row stands as written, a statement of its date.

**What ran.** A relay-server profile on a host with one TCP port forwarded from a public IPv4 address, at a release build of main a304c9700, and a client and a dialer on another host behind NAT. Two windows on the same relay: nothing declared, then the forward declared.

**What the section now says, rule by rule.**

- Rule 2 was measured. With nothing declared the hop protocol was not offered, the client held no reservation and the dialer's circuit was denied, while both peers held a connection to the forward. With the forward declared, the only difference, the hop was offered, the client's reservation carried the declared address, and a dialer whose only route to the client was that circuit connected through it, with no socket between the two peers. The relay's own `direct_inbound` stayed `unknown` for the nine hours, and the administrative status named the address `declared`.
- Rule 1 was exercised on its accepting side alone: a declaration with the forward's IP and the listen port was accepted. Its refusals rest on the tests of #796.
- Rule 3 was not measured: both peers were given the relay's address by configuration, so the run cannot say whether the relay advertised it.
- Rule 4 was not exercised: the relay's AutoNAT client had no eligible server, so no evidence about the declared address existed to withhold on. `withheld: false` throughout was the absence of evidence. This is the limit the note of 2026-11-29 above foresaw, and rule 4 still rests on its test.
- Rule 5 was not measured: no unauthorized peer was tried, and the relay keeps no per-peer count.

**Still not measured on a forward**, each named in the record: UDP and QUIC, IPv6, a wrong or stale declaration (the case Security implications describes), an AutoNAT verdict on the forward from a public-addressed peer, application traffic over the circuit, and hole punching across two NATs (client and dialer shared one host and one egress).

**Why an amendment.** A reader who followed the old text is wrong nowhere: the rules are as they were. What changed is one sentence about evidence, which the plan's §14 consumes.

