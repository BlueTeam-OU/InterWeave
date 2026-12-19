# Mandatory Internet reachability design

Status: normative architecture for the standard-v1 rust-libp2p backend, implemented from Stage 11 (closed 2026-09-27) in `crates/transport/libp2p` and composed from Stage 12 in `crates/transport/composition`; the dated "Where it runs" and "A <date>" paragraphs below record how each rule is built.

ADR-0035 supersedes the earlier conditional reachability scope. The standard v1 build includes **AutoNAT v2 client + Circuit Relay v2 client + DCUtR**. Relay-server and AutoNAT-server roles are supported infrastructure modes but are not automatically enabled on every peer.

## 1. Goals

The reachability layer must let an authorized peer participate when it is:

- directly reachable on a public address;
- behind ordinary home/office NAT;
- behind a firewall that permits outbound connections;
- behind NATs where hole punching works;
- behind NATs/CGNAT where hole punching does not work but a relay is reachable;
- moving between networks while the daemon/PeerId remains stable.

It must preserve these existing invariants:

- PeerId remains the only transport authentication principal;
- EndpointId routing is above connection establishment;
- discovery does not grant trust;
- relay/probe infrastructure does not automatically become data-plane trust;
- ConnectionManager/root dial admission still owns connection policy;
- no durable message queue appears merely because a path is temporarily unavailable;
- broadcast remains GossipSub and direct remains `/direct/3.0.0`.

It does **not** promise universal direct connectivity. Relay fallback is the standard availability path when direct reachability/hole punching fail.

## 2. Selected protocol stack

| Mechanism | Standard-v1 role |
|---|---|
| TCP listen/dial | required base transport |
| Noise + Yamux | required secure/multiplexed connection |
| Identify | required capability/address observation; explicitly wired |
| AutoNAT v2 client | **required** direct-reachability evidence |
| AutoNAT v2 server | supported explicit infrastructure role |
| Circuit Relay v2 client transport | **required** relay fallback/reservation client |
| Circuit Relay v2 server | supported explicit infrastructure role |
| DCUtR | **required** relayed-to-direct upgrade attempt |
| mDNS | optional LAN peer discovery |
| static bootstrap | discovery only, not relay authority |
| Kademlia | default-on peer-routing discovery when configured; no relay/provider records |

AutoNAT v1 is not the new implementation target. The design targets AutoNAT v2 and uses SPIKE-004 to pin the exact rust-libp2p API/version behavior before production implementation.

## 3. Component ownership

```text
                         TransportRuntime
                              |
                              v
                      ConnectionManager
                              |
                +-------------+--------------+
                |                            |
        ReachabilityManager             AddressBook
                |                            |
       +--------+---------+                  |
       |        |         |                  |
    AutoNAT   Relay     DCUtR <--------------+
       |      Manager   Manager
       |        |         |
       +--------+---------+
                |
                v
           Swarm task
```

### ReachabilityManager owns

- normalized direct-inbound reachability evidence;
- AutoNAT observation aggregation/expiry;
- aggregate connectivity health;
- target relay reservation count based on current direct evidence;
- state transitions caused by network/address change.

It must not own PeerId trust, peer discovery, endpoint routing, or application retries.

### RelayManager owns

- eligible relay candidates;
- reservation acquisition/renewal/failover;
- active reservation state and relay-derived listen addresses;
- relay-server resource state when that role is configured;
- relay circuit diagnostics.

It does not grant trust and is not a DiscoveryProvider.

### DCUtRManager owns

- eligibility/cooldown for direct-upgrade attempts on authenticated trusted relayed connections;
- bounded concurrent hole-punch attempts;
- success/failure diagnostics;
- notification to ConnectionManager that a direct path exists.

It never closes a working relay path merely because an upgrade attempt failed.

### ConnectionManager remains policy owner

ConnectionManager:

- decides/records preferred path class;
- applies per-peer/global connection limits;
- applies direct/relay retry/backoff;
- owns root dial-admission state;
- retires redundant relayed peer connections once a stable direct path is the announced one — a punched upgrade past its stability interval, or a dialled direct connection (step 9);
- exposes path state to transport health/diagnostics.

NetworkBehaviour-originated dial requests from AutoNAT/relay/DCUtR remain subject to the same root gate and diagnostic attribution. Dial result accounting follows ADR-0011's address-scoped policy: a Noise identity mismatch quarantines/failure-scores the attempted address, not the expected trusted PeerId, and never-successful poisoned addresses cannot peer-wide suppress an eligible known-good route.

Inbound Internet listeners also apply the pre-Noise pending/rate/timeout admission limits from `transport/libp2p/SECURITY.md` before any connection class can be known.

## 4. Connection classes and protocol admission

Mandatory Phase 9 adds a legitimate control-plane peer class from ADR-0036.

```text
DataPlaneTrusted:
    peer in trust.allowed_peers

ConnectivityInfrastructureOnly:
    peer NOT in trust.allowed_peers
    AND peer in transport.connectivity.infrastructure.allowed_peers

Unauthorized:
    neither
```

A data-plane trusted peer may also serve relay/AutoNAT roles. An infrastructure-only peer may not become an application peer simply because a Noise/Yamux connection exists.

### Protocol matrix

| Protocol | data-plane | infrastructure-only |
|---|---:|---:|
| Identify / bounded ping | yes | yes |
| AutoNAT v2 | eligible | eligible |
| Relay v2 reservation, and circuit control *with that peer* | eligible | eligible |
| Relay v2 circuit as destination peer | yes | no |
| GossipSub | yes | no |
| direct v2 | yes | no |
| endpoint directory | yes | no |
| Kademlia routing | trusted policy only | no |
| DCUtR as destination peer | yes | no |

Relay is the one protocol with two rows, and that pair is the distinction the table turns on: **who an exchange is WITH is a different question from who it is FOR.** Reserving or renewing a slot on a relay is an exchange with that peer for the purpose it was authorized for. A circuit whose far end *is* that peer uses it as an application destination and is refused — a circuit carries the data plane by construction. A relay may carry a circuit without becoming a party the circuit may terminate at. DCUtR has a single row and it is already the destination one, so the circuit row says for circuits what that row has always said for hole punches. (ADR-0036 Amendment 2026-09-03.)

GossipSub must blacklist/exclude infrastructure-only PeerIds. Direct/endpoint managers reject their application requests. Kademlia manual insertion rejects them. No network content can modify either allowlist.

## 5. Direct reachability evidence

Reachability is evidence, not identity/trust.

### State

```text
DirectInboundState =
    Unknown
  | VerifiedPublic { verified_addrs, evidence_until }
  | NotVerified { last_failure_at? }
```

`NotVerified` deliberately does not claim a particular NAT type. It means the current evidence does not verify direct inbound reachability.

### Candidate addresses

The manager may test candidate direct addresses from:

- configured external addresses;
- local listener/external-address manager candidates;
- authenticated Identify observations that are plausible Internet addresses;
- implementation-specific externally observed addresses accepted by the address manager.

Private/LAN addresses are never promoted to Internet-public solely because they were configured or echoed by a peer.

### AutoNAT-v2 evidence rule

Per-address observations are keyed by:

```text
(tested_address, probe_server_peer_id)
```

Each observation is keyed by `(tested_address, server)` and carries that server's latest success and latest failure with their times; each server counts once, with its latest word (`AUTONAT.md` §4).

Default architecture targets:

- minimum distinct successful authorized servers for `VerifiedPublic`: **2**;
- evidence TTL: **15 min**, for a success and for a failure alike;
- retry after a failure: **30 s**, exponentially/backoff bounded by **5 min** — the re-test's own two numbers, applied to a re-test rather than read from a configuration key (`AUTONAT.md` §4, Amendment 2026-09-09 (ii)); until A 2026-11-14 they were the dial gate's constants, and the gate's ceiling for a data-plane peer is now 30 s (§12);
- refresh cadence while verified: **5 min**;
- max candidate addresses tested per cycle: **4**.

The client's in-flight bound and per-probe timeout are the pinned crate's own (10 and 10 s) and are not configurable; the 2 and 15 s an earlier revision of this list named were keys nothing could honour.

`VerifiedPublic` for an address is entered only when at least two distinct currently authorized AutoNAT servers have recent success for that exact normalized address. One success remains useful diagnostics but keeps aggregate state `Unknown`/not fully verified.

A fresh contradiction does not instantly flap the state. The manager uses bounded hysteresis: verified state remains until evidence expires unless two distinct authorized recent failures invalidate it sooner. Network-interface/listener changes immediately invalidate evidence for addresses no longer owned/listened.

A lying/misconfigured authorized server can influence evidence, so this is not a Byzantine reachability proof.

## 6. AutoNAT v2 server role

Every standard build supports the server role; profiles enable it explicitly for infrastructure capable of dial-back service.

Server policy:

- serve only PeerIds locally authorized as data-plane or connectivity infrastructure;
- reject arbitrary Internet clients in this private-network v1 design;
- prefer globally routable observed remote addresses for Internet probes;
- use explicit concurrency/rate limits;
- never grant data-plane trust based on successful probing;
- never persist application payloads;
- log only bounded probe metadata, never application data.

Default architecture budgets:

- concurrent inbound probe services: **8**;
- per-client probe starts: **2/min**;
- global probe starts: **60/min**.

The per-probe timeout an earlier revision listed here (**15 s**) was a key nothing could honour: the pinned server's request and dial-back bounds are 10 s in code, and `AUTONAT.md` §7's note of 2026-09-18 records its removal.

AutoNAT-v2 traffic itself is connectivity control traffic and is separately accounted from direct/GossipSub payload traffic.

## 7. Relay candidates

Relay candidates come from two sources only:

1. `transport.connectivity.relay.client.static_relays` — operator-configured multiaddrs containing relay PeerId;
2. only when explicitly enabled, fresh Identify capability observations for already known/authorized peers advertising the relay HOP/server protocol.

`use_authorized_identify_relays` defaults **false**. Static candidates have strict selection precedence until they cannot satisfy the configured active-reservation target; Identify-learned candidates are fallback topology hints, never automatic promotion of trusted contacts into infrastructure use.

Kademlia provider/value records, ChannelIds, EndpointIds, and application payloads are **never** used as relay service advertisements.

A candidate is eligible only when:

- its PeerId is DataPlaneTrusted or ConnectivityInfrastructureOnly;
- at least one usable address is known;
- relay-server protocol support is configured or freshly observed;
- it is not in relay retry backoff;
- adding it does not exceed reservation/connection/resource limits.

Fresh Identify evidence supersedes cached capability observations. `use_authorized_identify_servers` likewise defaults **false**, and since `AUTONAT.md`'s Amendment 2026-09-09 it governs which servers this profile DIALS rather than an order among peers already connected: static AutoNAT observer configuration is what the profile guarantees to dial, Identify-learned authorized servers are dialled only after explicit opt-in, and the client picks freely among the outbound connections that result — a server that dialled us is never eligible, because the dial-request protocol is offered only on connections this profile opened — there is no preference it can be asked to honour. Advisory capability observations may be cached with bounded freshness using the existing peer-cache capability mechanism, but capability does not imply availability or infrastructure consent.

## 8. Relay reservation lifecycle

### Targets

Default target reservations:

```text
DirectInbound Unknown/NotVerified -> 2 distinct relays
DirectInbound VerifiedPublic      -> 1 warm relay
maximum                           -> 4
```

The target is also capped by the eligible authorized relay population. A small deployment with only one eligible relay can be `Partial`, not stuck in an infinite acquisition storm.

### State per relay

```text
Candidate
  -> DialingControlConnection
  -> Reserving
  -> Active { relay_addr, expires_at, limits? }
  -> Renewing
  -> Active

failure -> Backoff -> Candidate
closed/expired -> remove advertised relay address immediately
```

Reservation retries use exponential backoff with jitter:

- minimum **5 s**;
- maximum **5 min**;
- successful reservation resets only that relay's reservation backoff;
- a denied/capacity-limited relay does not reset unrelated dial backoff.

Renewal starts before reservation expiry using the protocol/library-provided lifetime; if exact lifetime is unavailable at the abstraction boundary, renewal behavior follows the rust-libp2p client contract and is observed through reservation events. The architecture does not invent a permanent reservation.

### Relay address

An active reservation yields an ephemeral reachability address conceptually:

```text
<relay-address>/p2p/<relay-peer>/p2p-circuit/p2p/<local-peer>
```

The exact canonical multiaddr is produced/validated by the selected libp2p implementation. It is registered in the local address registry with provenance `relay-reservation`, relay PeerId, and expiry.

It is removed when:

- reservation closes/expires;
- relay becomes unauthorized;
- local profile shuts down;
- address is superseded/invalidated by protocol event.

No relay address is a durable endpoint/mailbox.

## 9. Relay-server role

Relay-server mode is an explicit infrastructure deployment role, independent of bootstrap/Kademlia roles.

Default architecture limits:

| Relay server resource | Default | Ceiling |
|---|---:|---:|
| reservations | 64 | 512 |
| reservations / PeerId | 1 | 4 |
| reservation duration | 1 h | 24 h |
| active circuits | 128 | 1024 |
| circuits a PeerId is party to, as source or destination | 4 | 16 |
| circuit duration | 1 h | 24 h |
| bytes / circuit | 64 MiB | 1 GiB |
| inbound hop streams in flight, per connection | 10 (the pinned crate's, no knob; there is no pending-control bound, `RELAY.md` §8's note) | same |

The implementation should use rust-libp2p relay server limits/rate-limiter hooks where available and enforce any project-level cap outside the behaviour if necessary.

Server authorization:

- reservation source must be locally authorized as data-plane or connectivity infrastructure;
- source/destination circuit requests are subject to bounded server policy;
- serving a relay request does not imply Channel/application membership;
- infrastructure-only clients do not become GossipSub peers of the relay daemon.

Relay server health reports capacity/denial reasons without exposing payload content.

## 10. Relayed destination connection admission

A trusted relay path does **not** authenticate the remote application peer by itself.

Inbound path:

```text
relay circuit arrives
  -> libp2p end-to-end secure connection negotiates
  -> remote destination/source PeerId authenticated
  -> root connection classification for that remote PeerId
  -> if DataPlaneTrusted: ordinary direct/GossipSub/endpoint protocol admission
  -> otherwise: close/reject data-plane connection
```

The relay PeerId and remote application PeerId are separate principals in diagnostics and policy.

When a relayed inbound transport does not expose the original source IP before the end-peer Noise handshake, the destination pre-auth layer accounts pending/rate limits against the **authenticated relay transport connection / relay PeerId** plus the global pre-auth caps. It must not mint unbounded pseudo-source buckets from circuit metadata. Relay-server `max_circuits_per_source_peer` is complementary at the infrastructure node.

## 11. Dial ownership and origins

All outbound attempts are tagged conceptually with one origin:

```text
direct-user-command
connection-reconcile
discovery-reconnect
kademlia-query
relay-reservation
relay-circuit
autonat-probe
dcutr-hole-punch
```

The root `DialAdmissionGate` evaluates:

- destination PeerId class;
- requested origin/purpose;
- global/per-peer connection limits;
- punitive and retry backoff (a data-plane peer's retry delay is 30 s at most, §12, A 2026-11-14);
- shutdown state;
- address/path policy;
- relay-specific limits where relevant.

A denied behaviour-originated dial must not reset normal peer backoff. Diagnostics preserve origin so Phase-9 behaviour cannot become invisible dial load.

Infrastructure-only PeerIds are dialable only for permitted connectivity origins, and the origins above divide exhaustively. The list corresponds one-to-one with `DialOrigin`'s variants; that enum is canonical and this section follows it rather than restating a set of its own. Two of the vocabulary names do not resemble their variant, so the correspondence is written out rather than left to be inferred:

| this section | `DialOrigin` |
|---|---|
| `direct-user-command` | `Manual` |
| `connection-reconcile` | `ConnectionManager` |
| `discovery-reconnect` | `DiscoveryReconnect` |
| `kademlia-query` | `KademliaQuery` |
| `relay-reservation` | `RelayReservation` |
| `relay-circuit` | `RelayCircuit` |
| `autonat-probe` | `AutonatProbe` |
| `dcutr-hole-punch` | `DcutrHolePunch` |

**Permitted: `relay-reservation` and `autonat-probe`, and only those.** Each is an exchange *with* the infrastructure peer for the purpose it was authorized for.

**Refused: every other variant.** `direct-user-command` and `kademlia-query` carry application traffic and routing outright. `relay-circuit` and `dcutr-hole-punch` name that peer as the DESTINATION of a data-plane path, which §4's matrix refuses. And `connection-reconcile` and `discovery-reconnect` are refused because both are *reconnection loops for peers this node wants a data-plane connection to* — neither may be the mechanism that re-establishes infrastructure.

**An infrastructure connection is re-established by the purpose that authorized it, and §8 already owns that path**: a lost reservation goes `failure -> Backoff -> Candidate -> DialingControlConnection`, and that control dial carries `relay-reservation`. AutoNAT is the same shape — the next probe cycle (§5) dials under `autonat-probe`.

**The gate enforces this and the runtime does not retry against it.** A reconnection-loop dial toward an infrastructure-only peer is refused `NotAuthorizedForDataPlane` at the root gate before a socket opens, and an authorization refusal settles the PEER rather than the address: the retry claim is cleared and the entry removed, because waiting does not make an unauthorized peer authorized. The residue is one refused attempt and one diagnostic per underlying failure, not a loop. (A refused *behaviour*-originated dial is the different case: the Swarm discards that denial with no `Dialing` and no `OutgoingConnectionError`, which is why the gate must record its own refusals.)

(Only the `relay-circuit` refusal is ADR-0036's Amendment 2026-09-03. `dcutr-hole-punch` was already refused by a matrix row that predates it — that row is what the amendment was modelled on. The rest of this split states what the shipped classification has always done.)

## 12. Path-aware peer dialing

Known addresses are classified:

```text
DirectVerifiedPublic
DirectConfiguredOrObserved
DirectLan
Relayed { relay_peer }
```

For a data-plane destination, default selection is direct-first:

1. reuse healthy direct connection;
2. start bounded direct dial(s) using normal address ranking;
3. after **750 ms** direct head-start, a usable relay path may start in parallel when no direct connection has completed;
4. first authenticated connection that satisfies policy wins the pending operation;
5. losing in-flight attempts are cancelled where safely possible;
6. relay remains eligible for future failover.

The 750-ms value is an initial architecture default subject to SPIKE-004 tuning, not a wire invariant.

**Two rules of the gate (A 2026-10-06, on rust-ui-dev's load flakes of 2026-10-06).** A successful inbound connection from a peer resets that peer's dial backoff: the peer has shown itself up, and that evidence outranks the timer, which stays for a peer that has not. And a `send` to an authorized peer that is not connected and has a known path dials once through this selection, bounded by the command deadline (`TRANSPORT.md` §Direct); a peer the gate holds — its dial backoff running with no untried address (ADR-0011 §Address-scoped failure, A 2026-10-01, lifts the backoff once for an address the peer has no record of, so a newly learned route is dialled through the same selection; clarified 2026-10-06 on #208), or every known path quarantined (quarantine is per address, §3; a single poisoned address never holds a peer with a good route) — is not dialled and answers `PeerUnreachable` at once — the bare code, since `TransportError::PeerUnreachable` carries no reason and its split stays carried (plan §17); what held it is readable in §19's row — `backoff_until` for a running backoff, `quarantined_until` when every known path is quarantined — with `last_outcome` `denied`, and the held send writes a `debug` connectivity line naming which (`observability.md`). Before these, a restarted peer stayed unreachable for the backoff's 30–60 s after it was back, and a send never dialled.

**A data-plane peer is redialled within 30 s (A 2026-11-14, the owner's word; ADR-0011 §Address-scoped failure).** A data-plane peer this profile holds a dial candidate for is redialled so that no more than 30 s pass between the settlement of one failed attempt and the start of the next, unless the scheduler's budget for the tick is spent, or the gate refuses the scheduler's dial for a reason that leaves the retry standing (the pending-dial or the connection ceiling, a superseded or full policy state, a peer or address delay still running, a backend refusal), when the retry waits for the scheduler's tick and is dialled at the first tick that admits it, since nothing wakes the scheduler when room appears; a circuit route's hold is its own (below, A 2026-10-21): at a 30 s retry a held circuit is refused and the peer's other routes are tried, and a peer whose every dial candidate is refused by a route hold, judged per relay (a second circuit through a held relay is held too), is retried at the later of 30 s and the end of the first of those holds, or at the first direct connection to the relay of any of the peer's held circuits: at once when no peer backoff is running, and at the end of the backoff when one is (a direct route's failure sets one and a relay hop's does not; the gate asks the backoff before the hold, so a retry made due inside it would be refused until it ended). The retry predicts the gate by the gate's own rule: past its 30 s it does not wait while the gate would admit a candidate. Pinned by `a_peer_held_through_two_relays_is_retried_when_the_first_is_admitted` (two relays: a retry every hold refuses waits for the first hold's end, and either relay's connection makes it due) and `a_relays_connection_makes_due_a_retry_whose_last_failure_was_another_route` (one relay, a direct route's failure between: a relay connection inside the peer backoff lifts the hold and leaves the retry at the backoff's end, and one after the retry was deferred to the hold makes it due at once), both in `crates/transport/runtime/src/connection_manager.rs`. The peer retry delay is 30 s at every attempt, but for the shorter first steps after the loss of an established connection (A 2026-11-17, the next paragraph) — until this amendment it doubled from 30 s to a 300 s ceiling — and the attempt count is kept for the peer's §19 row and the log, lengthening nothing. The per-address delay's ceiling is the same 30 s (`transport.connection_policy.address_backoff_max`), one delay serving the peer and its address, and the scheduler wakes at the earliest due retry, not at its next tick. Pinned by `the_peer_retry_never_waits_past_30s_whatever_the_attempt_count` (`crates/transport/runtime/src/connection_manager.rs`, every attempt count) and `a_peer_down_past_several_steps_is_redialled_within_30_s_of_its_return` (`crates/transport/libp2p/tests/reconnect.rs`: real sockets in paused time, the far end down for six failed attempts with every wait 30 s, back just after a failure and redialled within 30 s, the scheduler's tick 7 s so a tick-only scheduler would wait 35 s; and `the_wake_spends_the_ticks_retry_budget_and_the_tick_refills_it` beside it, the per-tick budget spent by the wakes and the tick together, so that exception is a bound per tick and not per wake). So a peer that returns after any outage is dialled within 30 s of its return by the side that holds a candidate for it, and a send the gate holds on a running backoff (above) is held for at most that long. Unchanged: the identity-mismatch quarantine (§3), the relay reservation ladder (§8), the DCUtR cooldown (§13), the relay-hop route hold, the lift floors (§14), and the AutoNAT re-test, which keeps 30 s rising to 5 min as its own numbers (§5). Not measured, by name: the cost on a phone of dialling each absent contact every 30 s.

**After the loss of an established connection the first retries are short (A 2026-11-17, the owner's word; ADR-0011 §Address-scoped failure).** When the last connection to a data-plane peer closes after holding 30 s or more, the delays between the settlement of one failed attempt and the start of the next are 1 s, 2 s, 4 s, 8 s and 16 s, and 30 s from the sixth failure on; the gate's peer backoff and the address's delay take the same step. A connection that held less than 30 s does not start the ladder again, and a peer this runtime has not been connected to keeps the 30 s step. A `send` inside a step is `PeerUnreachable` at once, as inside the 30 s. The case is a far daemon that restarts: a dial that meets it mid-stop no longer costs 30 s (`tests/automated-client/runs/2026-11-17-fleet-control-path.md` §2). Not built as this was written; built since: `crates/transport/runtime/src/loss_ladder.rs`, started by `ConnectionManager::record_peer_lost` when the runtime's open set for the peer empties, with the closing connection's age by the runtime's clock, and held over real sockets by `crates/transport/libp2p/tests/reconnect.rs`'s `a_peer_lost_after_a_held_connection_is_redialled_on_the_short_steps` and its control.

**Which local port a dial uses (A 2026-10-07, on p2p-network-dev's measurement of 2026-10-06).** A direct dial made by the ConnectionManager's retry, the discovery reconnect, a `send`'s dial-once or a manual `DialPeer` binds a FRESH local port (`PortUse::New`); a hole-punch dial and a dial to a relay (the reservation's control connection) keep the listen port (`PortUse::Reuse`), since a punch and a reservation need the mapped listen-port tuple. Reason: libp2p's default reuses the listen port on every dial, so both ends of a direct connection dial from and to the same two ports; after one end restarts on its old port, the first dial back carries the reverse of the old connection's 4-tuple, a stateful firewall's conntrack still holds that tuple in CLOSE and classes the SYN INVALID, and a ruleset that drops INVALID eats it before TCP sees it — measured 10.0 s in 7 runs of 7 (`nf_conntrack_tcp_timeout_close`, which another host sets differently, so the hang is host-dependent), the same send accepted in about 150 ms on a fresh port (`tests/direct-v2/tests/stage6_direct_over_the_wire.rs`); the firewall's own rule and table were not read (root-only). No gate rule reaches a dial the network eats, so the port is the fix, not a retry. The accepted cost: on such a connection the peer observes an ephemeral source port; the pinned `libp2p-identify` (0.48.0) translates an observed port that matches no listen port to the observed IP on each TCP listen port before anything becomes a candidate, so while a TCP listener is bound the ephemeral port itself enters nothing — neither the bounded candidate set (`candidate_scope.rs`) nor a dial-back — and the book learns a peer's addresses only through its two doors — the operator's, and the peer's, which is everything a behaviour learns or a peer or a third party asserts: Identify's advertised addresses, discovery's candidates, a dialled and authenticated route (ADR-0011, ADR-0052 rule 9) — never from a connection's source port. Rejected: a stall timer that retries on a fresh port only after the first attempt stalls (a second timer and more timing for the same outcome), and stating the hang as a limit (it is the remainder of the human client's restart flake). The runtime implements this after the text.

**A reuse dial the kernel refuses (A 2026-10-14, on p2p-network-dev's CI finding on #276).** A `PortUse::Reuse` dial whose bind or connect fails with EADDRINUSE is redialled once on a fresh port, as the pinned `libp2p-tcp` (0.45.0) already does for EADDRNOTAVAIL, for the relay reservation and a relay circuit; the fallback is counted (one count for the relay origins, one for the punch; the transport cannot tell reservation from circuit, nor report the local port it connected from — `DialOpts` carries a role and a port use and no origin); the first choice stays Reuse. A hole punch never falls back: from a fresh port it cannot meet the mapped tuple, so it fails at once with the refusal as its error, and is counted. The initiating end's punch dials as the connection's listener, but the responding end's is an ordinary dialer's dial (libp2p-dcutr 0.15.0, `InboundConnectNegotiated`), so the transport knows a punch by the addresses the hole-punch scope holds for each punch dial between its pending hook and its failure or establishment, not by its role. Kademlia queries and AutoNAT probes dial from a fresh port (`PortUse::New`): neither needs the listen-port tuple — AutoNAT v2's dial-back targets the advertised address, not the probe's source port, and a Kademlia peer learns the port through Identify's translation (above). The Kademlia crate builds its own query dials on the listen port (`DialOpts::peer_id(peer).build()`, libp2p-kad 0.49.0), and a built `DialOpts` cannot change its port use, so the runtime rebuilds each as the same peer dial on a fresh port, where it announces the dial's origin. Observed, not explained: on GitHub's ubuntu-24.04 runner a reuse dial failed outright with "Address already in use (os error 98)" (run 38557166369); not reproduced on a 6.17 kernel with TIME_WAIT left by plain, reuse-address and reuse-port sockets, a second dial from the same port, or parallel load. The table of origins is: New for the ConnectionManager retry, the discovery reconnect, a send's dial-once, a manual `DialPeer`, a Kademlia query and an AutoNAT probe; Reuse for the relay reservation and a relay circuit (both with the fallback) and the hole punch (no fallback). The runtime implements this after the text (`gated_swarm::port_use_for`, `port_fallback.rs`, `Attributing::dialling_peers_from_a_fresh_port`).

**Where it runs (2026-09-19, step 9).** At the `DialPeer` command (`runtime/path_race.rs`): a healthy direct connection is reused and nothing is dialled (1); the book's direct candidates are dialled recently-good first — an address that worked and has not failed since sorts ahead of every other, and the rest by fewest consecutive failures, so a fresh address comes before one that stopped answering (ADR-0011's preference; the peer-backoff rule reading known-good, §3, is unchanged) — one admitted (2); a circuit route in the book waits out the profile's `relay.client.direct_head_start` (750 ms, `RelayClientSettings::direct_head_start_ms`) and is dialled only if no direct connection has landed by then, at once when there is no direct candidate (3); the first authenticated connection is the peer's path as step 7 announces one (4); a losing attempt is NOT cancelled — the pinned Swarm has no way to abandon a dial in flight — so a direct connection that lands after the circuit is a second path and a circuit that lands after the direct is a redundant relayed connection, which the retirement closes when safe — behind any stable direct path, dialled or punched, since a redundant connection does not idle out: request-response spreads a peer's streams over every connection to it (5 is what the platform allows); the circuit route stays in the book (6). `tests/connectivity/tests/path_race.rs` pins a live direct route winning with the circuit never dialled and a black-holed one yielding to the circuit no earlier than the head-start.

**One circuit dial to a peer in flight (2026-12-18, on the destination-dependent desktop case's finding).** A circuit dial to a peer to which another circuit dial has been admitted and not yet settled is not made: once the gate has admitted it, it joins that dial (one the gate refuses — a held route, a quarantine, a backoff, a trust change, the drain — is answered with that refusal as any dial is, and the head-start race reports it), and its caller is answered as if it had been dialled (`Dial`, `DialPeer`, the head-start race; a held send dials through `DialPeer`'s selection only while no dial to the peer is in flight, so its circuit joins only through the race that selection arms). The join is per PEER, whichever relay the dial in flight goes through, for every origin that takes its route from the book (the scheduler, `DialPeer` and the discovery round, a held send, the head-start race; ruled 2026-12-18, GZCoord `01a2896a-f936-7cc1-bf4e-cdddd7aa988e`): what such a dial waits is that dial's settlement, at the latest the handshake timeout (`transport.pre_auth.handshake_timeout`, 10 s by default and 5 to 30 s in a profile, the redial bound's own 30 s at most; a substrate built with a longer one waits what it set), and a peer is not handed two circuits through two relays by two origins that never chose a relay. A `Dial` whose address names a circuit through ANOTHER relay than the one in flight is the caller's own route and is dialled: answered `Ok` on a join, it would report a route nothing had tried (`runtime/dialing.rs`'s `joins_a_circuit`, the `Dial` command's route `Named` and every other origin's `Book`; pinned by `a_dial_through_another_relay_is_dialled_while_a_circuit_dial_is_in_flight`). The reconnect scheduler passes over a peer whose every dial candidate (and it holds one) would join — a circuit, with such a dial in flight or a relayed connection to the peer open (below) — without taking its retry or spending its tick's budget, and asks again at its next tick, leaving the retry to that dial's settlement or, beside an open relayed connection, to the connection's close, after which the next tick takes it (no connection's close schedules a retry, so a cleared one would be lost) — rewritten by a failure that reschedules, removed by a success, still due otherwise (`ConnectionManager::take_due_retries`); a peer with a direct candidate as well is taken, and the scheduler dials the direct route while its circuit routes join. Every origin that dials a circuit — the scheduler, `Dial`, `DialPeer` and the discovery round, a held send, the head-start race above — passes the one admission site that asks it (`runtime/dialing.rs`'s `attempt_dial`). Why: each origin's own guard saw only its own kind (the scheduler its claim, a send and the reconnect round any dial in flight, the race only a direct connection), so a command's circuit dial and the scheduler's retry, made due by the relay's first connection (the relay-hop paragraph below), were both made in one turn of the runtime's loop, and the relay carried two circuits to one peer to its circuit limit (`tests/desktop-e2e/tests/hole_punch_nats.rs`, one run in sixty). Not joined: a direct dial, which is how a relayed peer reaches a direct path; and a circuit dial beside an OPEN relayed connection, since a second path through another relay is §25 item 2's (`tests/connectivity/tests/relay_failover.rs`) — and that second path is `Dial`'s alone (ruled 2026-12-18, the same message): beside an open relayed connection to the peer, an origin that takes its route from the book dials no circuit, since the relayed connection is the path its circuit leg exists to get and a second one spends the relay's circuit budget on a connection nothing retires until a direct path is stable (§3). `DialPeer` there dials the direct candidates alone, which is how a relayed peer reaches a direct path, arms no head-start fallback, and with no direct candidate answers `Ok` with nothing dialled, as step 1 answers beside a healthy direct connection. The runtime does this at the one decision every origin passes (`runtime/dialing.rs`'s `joins_a_circuit`: a book route's circuit dial beside an open relayed connection joins it once the gate has admitted it, answered `Ok` with nothing dialled, and one the gate refuses is answered with the refusal), and `DialPeer` arms no race there (`commands::dial_peer`); the reconnect scheduler is held by the same decision — a retry can stand for a connected peer, scheduled by a dial that failed after the connection opened, and its walk's circuit routes join the relayed connection while its direct ones are dialled. Pinned by `one_circuit_per_peer.rs`'s `a_dial_peer_beside_an_open_relayed_connection_with_no_direct_route_dials_nothing`, `a_dial_peer_beside_an_open_relayed_connection_dials_the_direct_route_alone` and `a_retry_due_beside_an_open_relayed_connection_dials_no_circuit`. Pinned over real sockets by `tests/connectivity/tests/one_circuit_per_peer.rs` (the scheduler's retry while a command's circuit dial is in flight, in the desktop case's order; `DialPeer` and `Dial` while one is in flight); the head-start race's deferred circuit meeting one in flight is not measured there.

`PeerUnreachable` has two shapes and the caller must not read the second as the first. On a **dial** path — `DialPeer`, the reconnect scheduler, a relay failover, and since A 2026-10-06 a **send** to a not-connected peer with a known path, which dials once through the selection above — it is returned only after the caller deadline/path budget is exhausted, and means "every path was tried". The immediate shape remains for one case: a send to a peer the gate holds — its dial backoff running with no untried address, or every known path quarantined — is returned at once — the bare code; what held it is `backoff_until` or `quarantined_until` in the peer's §19 row, `last_outcome` `denied`, and a `debug` connectivity line — and means "the gate holds this peer now", not "every path was tried". *(Clarified 2026-09-19 from PR #106's review, when a send never dialled — `SendDirect` → `NotConnected` → known addresses → `PeerUnreachable`, `crates/transport/libp2p/src/runtime/commands.rs` — and the immediate shape covered every send; rewritten A 2026-10-06 with the dial-once rule, which the runtime implements after this text.)* The public transport error taxonomy does not expose NAT internals.

**A circuit that fails at its relay hop (A 2026-10-09, on #245's measurement after a daemon restart).** A `/p2p-circuit` book dial that fails before its relay was reached — no direct connection to the relay (any transport failure), or, with the relay connected, the relay client's circuit request dropped unsent — is settled as the relay hop's, not the destination's (ADR-0011 §Address-scoped failure): the circuit address is ranked down, the peer is not backed off, the route is kept, and — since A 2026-10-21 — the circuit route through that relay is held for the hold's own ladder, 30 s doubling to 5 min on the peer's attempt count (until A 2026-11-14 the peer's failure delay, which then went flat at 30 s while the hold kept the ladder: a relay that stays down is asked less and less often), refused to every caller (the scheduler, `DialPeer`, a held send's dial, the path race, the discovery round) with the hold and its remainder named, the peer's other routes staying admitted; the reconnect is scheduled at the peer's ordinary delay (later, when every candidate is held: the 30 s paragraph's exception, A 2026-11-14) and marked as waiting on that relay — the first direct connection to the relay makes it due now, as it does the retry of every peer whose hold through that relay it lifts, and releases the route hold — or at once, when that connection was established after the dial was admitted and before its failure settled; in both cases a peer backoff still running, which the gate asks before the hold, moves "now" to its end (ADR-0011, the 30 s paragraph); a relay already up at admission keeps the ordinary delay — once per failure, the gate still judging the dial. A failure the relay or the destination answered, and any non-transport error (an identity mismatch keeps its quarantine), are scored as before. A relay that stays down costs the hold's ladder for its routes, for every caller (before the hold, measured 2026-10-21 on a phone, only the scheduler kept it: 357 redials of one peer in thirteen minutes); a connection to any other peer makes nothing due. The hold is book state beside the quarantine, reported apart from it.

## 13. DCUtR eligibility and lifecycle

DCUtR applies only when:

- the remote application PeerId is DataPlaneTrusted;
- an authenticated relayed connection to that peer exists;
- no healthy preferred direct connection already exists;
- the peer negotiates DCUtR;
- per-peer/global attempt limits and cooldown allow an attempt.

A circuit is dialled, and listened on, once its relay's Identify has arrived or a bound has passed (`DCUTR.md` §2, A 2026-12-12): the candidates an attempt sends are fixed when the relayed connection comes up. Built in the runtime, which holds the relay client's hop requests on that connection (`crates/transport/libp2p/src/circuit_hold.rs`, timed over real sockets by `tests/connectivity/tests/circuit_hold.rs`); no run of the daemons has yet been read for it (`DCUTR.md` §2).

Defaults:

- max concurrent hole-punch attempts: **4**;
- max attempts concurrently per peer: **1**;
- failure cooldown per peer: **5 min**;
- direct stability period before retiring redundant relay peer connection: **10 s**.

State:

```text
RelayedConnected
   |
   | eligible
   v
HolePunching
   | success                    | failure/timeout
   v                            v
DirectCandidateStable       RelayedConnected
   |
   | stability period
   v
DirectPreferred
   |
   `- retire redundant relayed peer connection when safe
```

Success yields a new direct libp2p connection. Existing streams are not modeled as migrated. After the configured stability gate, runtime emits `PeerPathChanged { previous: relayed, current: direct, reason_class: dcutr }` (the in-process Rust field is `reason`; the wire and `TRANSPORT.md` say `reason_class`) for an already-logically-connected peer; it does **not** emit a second `PeerConnected`. New direct requests/pubsub streams prefer the stable direct connection. The relay reservation itself may remain warm for inbound failover according to reservation target policy.

DCUtR-originated dials are attributed `dcutr-hole-punch` and must pass the root gate for the actual remote data-plane PeerId, and the `DCUTR.md` §6 address-class rule (ADR-0052) before any socket.

## 14. Network-change handling

The daemon may survive Wi-Fi/ethernet/VPN/hotspot changes without changing PeerId.

On listener/interface/address changes:

1. invalidate AutoNAT evidence for removed direct addresses;
2. update candidate address registry;
3. move direct state toward `Unknown` until fresh evidence arrives;
4. raise relay reservation target to private/unknown default immediately;
5. retain still-functional relay control connections/reservations if OS/network permits;
6. trigger bounded re-probe/reconciliation with jitter;
7. do not replay messages that failed during the transition.

A later verified-public result may reduce warm relay target from two to one but never below the configured public target.

**The keepalive and the hold are ADR-0068's (2026-11-14).** The rules below that ping a connection or keep one past the idle timeout — relay control connections (2026-09-26, in the step-10 paragraph), relayed connections and a refused ping (A 2026-10-25), one held direct connection per data-plane peer (A 2026-11-13) — are decided in ADR-0068, which states them as eight numbered rules with their alternatives and cost. This section keeps what that record cites and does not restate: where each runs, the crate facts, the measured figures, the named tests and what is not proved. A change to a rule is made in ADR-0068 and this section follows; a change to the mechanics that leaves the rules standing is made here.

**Where it runs (2026-09-19, step 10; the detector's second source A 2026-10-09, below).** A network change IS a change in the set of IP addresses the runtime knows this host to have — fed by the listeners' bound set and, where a platform supplies one, its view (below) — compared without the interface-scoped ones — loopback, unspecified, link-local — after the first bind (`runtime/network_change.rs`); a wildcard listener reports each interface's address as it comes and goes, so an OS-level change arrives as the same listener events a `Listen` or `StopListening` command raises, and an interface change that leaves the known set intact is not seen (the platform's view is the second source, A 2026-10-09 below). It is detected ONCE, by the runtime, at the event that moved the known set — a listener event, or the platform's view (A 2026-10-09, below) — and reported; only a change that REMOVED an address invalidates what was known — item 1 speaks of removed addresses, and an interface coming up, a VPN, or a wildcard listener reporting one more of a multi-homed host's addresses at startup says nothing against the addresses still held, so it is offered as a candidate and forgets nothing. A removal is told to every subsystem in the same turn — with the AutoNAT client off as well, which the client's own comparison never covered: (1)–(3) the AutoNAT adapter's `network_changed` sends the verdict to `unknown` and publishes it, withdraws the advertised addresses, restarts the wrapper's listener set, offering again at once the listeners still bound on an IP the known set still holds — a listener still bound on an IP the platform's view said departed is not offered, and is offered again only if the IP returns to the known set: the filter (`NetworkSet::holds`) runs at the change-turn and tick offer sites of AutoNAT and DCUtR; the `NewListenAddr` offer to DCUtR runs after the listener is observed and only if the known set holds it (e70747ce; A 2026-10-09); the AutoNAT filters are pinned by no test that fails on their removal, since AutoNAT offers only probeable listeners and this host has none — a public-IP row is where it would show, and prunes the departed candidates on the next tick; (4) the published `ConnectivityChanged` is what the relay target follows, in the same turn; (5) a control connection or a reservation over an address still bound is kept; one over an address in `removed` — matched on the LOCAL endpoint's IP where that IP appears in `removed` and in no address still bound: `removed` holds departed IPs of the known set while an outbound relay control connection runs from the listen port bound to the unspecified address (`PortUse::Reuse`, §12), or from an ephemeral port when no listener of its family is bound, so a full-multiaddr match would close nothing, and two listeners on one IP (TCP and QUIC, or two ports) losing one keep the IP bound and close nothing either; the LOCAL IP of an OUTBOUND connection is not reported by libp2p (libp2p-tcp binds every dial to the unspecified address), so the runtime records the kernel's route source toward the remote at establishment and matches that, and a connection dialled by NAME records none and is closed on any departure, one reconnect being the cost (Stage 11, #129) — is CLOSED by the runtime at the change — **the rule since 2026-09-26** (SPIKE-004 phase B, node row `ifchange`): as first built the runtime closed nothing and trusted a connection that died with its interface to "close on its own", and measured, for the 120 s after an interface removal and the 120 s after reconnection on a new address, the client lost and rebuilt no reservation, still counted two peers, and neither relay saw its connection end — a connection whose local address is gone cannot be functional, and item 5's "if the OS permits" was never meant to keep it; the closed connection takes the ladder with its jitter (§8). A path that dies WITHOUT an interface event — a NAT rebinding, a carrier drop — is covered by the second rule of the same day: **relay control connections carry a keepalive** (the owner, 2026-09-26, "keepalive yes", relayed by p2p-network-dev-01 in GZCoord `01a0dda0-5b20-7217-a603-815dbbb74e1f`; its traffic and battery cost is the accepted price of a client not believing itself reachable through a relay it cannot reach) — the bounded ping §4's matrix already admits on infrastructure connections, at the crate's default interval, on the connections of relay control PEERS only; a missed liveness closes the connection and takes the ladder exactly as a removal does. As built (Stage 11, #129) the UNIT is the relay control PEER, not a connection — libp2p-relay 0.22.0 names no connection for a reservation outside the crate (both public `ReservationReqAccepted` events carry a PeerId and no ConnectionId) — so every connection to such a peer is pinged, whatever its class, and a missed liveness (two failures in a row) closes only the connection whose own ping failed; the ping runs at BOTH ends: the client pings the relay it holds an active reservation on, and the relay pings each peer holding, or having held until its last connection closes, one of its reservations — without the relay's ping a rebuild after an interface change stalls, the relay keeping the dead reservation and refusing the client's new one for per-peer room until it lapses — and every end ANSWERS pings on infrastructure connections, so `ping` is in a relay-configured profile's protocol set there. Both rules were built by p2p-network-dev in one PR with RELAY.md §8's hop gate (#129); (6) every reachability candidate is due for a re-test within one crate tick of jitter (`NETWORK_CHANGE_JITTER_MS`), drawn apart; (7) nothing is replayed — the runtime holds no frame to replay, and an exchange the transition failed was answered to its caller. DCUtR state is rebuilt too (`architecture/contracts/CONNECTIVITY.md`), and since gzapi-org/InterWeave#257 (A 2026-10-11) the CRATE is rebuilt with it: libp2p-dcutr keeps every candidate it was offered in a cache nothing outside it can reach (an LRU of 20) and writes it into every new relayed handler's CONNECT, so a removal builds the behaviour again — the old cache, with the departed network's addresses, goes with the old instance (the gap #250 recorded) — and the wrapper gives the new instance what still holds: the direct connections the old one was told of, replayed from its own record, and the PUBLIC observations peers made of this host, except those on an IP that left; the departed IPs are remembered (`MAX_DEPARTED_IPS`, the oldest forgotten first, an IP struck when it joins again), so a late observation on one is withheld at both doors to the crate — the forward of a peer's observation and the replay. Every attempt in flight is given up — it keeps its per-peer permit while the crate's handler on the kept relayed connection runs on (a handler is not stopped by a rebuild; its events reach the new instance), but the crate's punch-dial RETRIES end with the replaced instance, so whatever ends a given-up attempt — the outcome the new crate reports for the handler's round, the failure or class refusal of a punch dial the wrapper still had in flight, the relayed close, the horizon — ends it `Abandoned` with no cooldown, a landed punch excepted, which is `Succeeded`; every cooldown is lifted, and a punched connection in its interval stops being judged. The consumer is told as `NetworkChanged { removed, added }`. `tests/connectivity/tests/dcutr.rs` pins the report, an addition leaving the cooldown standing, a removal lifting it, the kept reservation, a given-up attempt's kept permit, and — since #257 — that an address on a departed IP is not sent in a later CONNECT while a held listener reaches the rebuilt crate and the punch lands, over real sockets; the AutoNAT half is the adapter's unit test, since loopback yields no evidence to invalidate.

**A 2026-10-09 (Stage 17 step 5: the platform's view is the detector's second source; architect-cto's ruling GZCoord 01a1204e, built by p2p-network-dev-01 on `feat/network-change-binding`).** The one detector (`runtime/network_change.rs`) compares IP SETS, not listener multiaddrs, and has two sources: the listeners' bound set, as above, and the platform's `NetworkView { addresses }` — a SNAPSHOT of every address of every network the platform reports usable, never a delta, handed in by `SwarmRuntime::network_monitor()` / `NetworkMonitor::report` (`ComposedRuntime::network_changed`, `EmbeddedHost::network_changed` for the Android Service), never blocking, the latest view winning. Each source's observation is compared with that source's previous one and the difference applied to the one known set; a change is reported only when the known set moves, so the listeners' later poll reports nothing the view already said, a lasting disagreement between the sources is reported once, and the same set twice is no change. Before the first view the platform's view is unknown, not empty, so the first view removes nothing it never named; an empty view is offline. The view carries addresses and, A 2026-10-26, which of them the platform classifies as lying on no local network (below) — no network ids, interface names or carrier facts: host-specific concepts stop at the platform bridge (ADR-0001's layering; `human-client-android.md` §Android network lifecycle), and the runtime has no use for them; a Wi-Fi reconnect that returns the same addresses is therefore no change at this layer, and the connections prove themselves by their own keepalives (§14's relay keepalive among them). Two listeners on one IP losing one is no change (the IP stays known); a port-only listener change (a `StopListening` on one port with the IP still bound) no longer invalidates AutoNAT evidence — an accepted limit: nothing in production issues one. On a change that ADDS an address, `ConnectionManager::network_added` lifts the dial gate's PEER backoff of every classified peer — data-plane-trusted and infrastructure alike, since an addition makes the host's earlier dial failures stale, and the gate's peer backoff is for a peer that refused, not one the host could not reach; an unauthorized peer is lifted nothing — and makes the retry scheduler's unclaimed retry due at once for the data-plane-trusted peers only (the scheduler's own dial to an infrastructure peer is refused; that peer's redial is its adapter's), each through the root dial gate at its own rate; attempt counts are kept, so a failed redial resumes at the NEXT step of its cadence, never from the start (the relay ladder's steps rise; a data-plane peer's are 30 s each since A 2026-11-14, or the loss ladder's 1 s to 16 s while the peer is on it, both §12); address quarantines are untouched. Of address state the lift changes one thing (ADR-0011 A 2026-11-19; built 8dbcbc1ea, `ConnectionPolicy::clear_newest_proven_failures`, pinned in `connection_manager.rs` by `an_addition_dials_the_route_that_last_worked_before_an_untried_one` and the four tests the ADR names beside it): for each peer it lifts, the consecutive-failure count of that peer's most recently proven book entry is set to zero, so the route that last worked ranks first again and is the one the due retry dials, where failures made while this host's own address was gone had let an untried learned address rank before it; every other entry keeps its count. An addition that arrives after the floor's end and before the retry that the lifted dial's failure set is due lifts the peer again and clears the count again (the limit ADR-0011 records, measured in the state machine by `an_addition_between_the_floor_and_the_due_retry_clears_the_count_again`; no bound is built). The lift is bounded by a LIFT FLOOR (ADR-0011 A 2026-10-09): one lift per peer per cadence first step — 30 s for a peer's schedule, `retry_min` for the relay ladder — measured from that peer's previous lift, so repeated additions (a LAN router's new IPv6 prefixes, a flapping VPN or Wi-Fi, the two sources lagging) redial a held-off peer at most once per floor. The FIRST FILL of an empty known set — an Android Service started offline, whose first discovery round and relay tick fail and set the backoffs — is reported as no change and invalidates nothing, but runs the addition's lift, so coming online is not left to the backoffs. While a view is present it is AUTHORITATIVE for the addresses it names: the listeners' source adds to the known set and never removes an address the view still holds, so a listener closed while the platform still reports the address (nothing in production does; `remove_listener` only) leaves the set intact and the view's later departure is the removal; an empty FIRST view removes nothing the listeners bound. The relay client's reservation ladder is made due on the same addition — unless the relay peer's gate backoff still stands after the same call (ADR-0011 A 2026-10-09, the two floors; `ReservationManager::network_added` takes the gate's hold, af803ee3, 35029a68) (`ReservationManager::network_added`; ruled 2026-10-09: a relay-only profile after offline → online is the Android case, and waiting out the relay backoff leaves the node unreachable for nothing), the relay tick asking at once, its attempt count kept so a failed ask backs off at the ladder's next step — which is what "bounded by the ladder's own floor" means; measured (`relay_client.rs`): the ladder alone was not enough, because the offline failure had also put the relay PEER in the gate's backoff, hence the lift above. The AutoNAT servers' gate backoff is lifted by the same rule, but nothing makes the AutoNAT client re-ask on an addition: for them the lift takes effect when their own schedule dials. A removal keeps §14's rules above. An embedded-android profile's listeners are wildcard addresses only, refused at config load otherwise (`ConfigError::AndroidListenerNotWildcard`): Android names no stable address, and a listener on a specific address dies with its IP. `tests/connectivity/tests/network_change.rs` pins, between real runtimes: a view removal closing connections while the listener is still bound; an addition redialling a held-off peer at once, with the no-view control waiting; two listeners on one IP as no change; the composition's and the embedded runner's tests pin the view's REMOVAL through their bindings; `relay_client.rs` pins the ladder made due.

**A 2026-10-14 (the view carries the platform's DNS facts; architect-cto's ruling, built by p2p-network-dev-02 on j30).** On a platform whose system resolver the runtime cannot read (Android since #277: the read panics before an Activity exists, so `start` builds an empty resolver and reports `ResolverUnavailable`), the platform's view carries the active network's DNS facts beside its addresses: `dns_servers` (the network's resolvers, by IP) and `private_dns` (the strict-mode Private DNS host name, else none), and — A 2026-10-20 — the view says which of two things an empty `dns_servers` with no strict mode means, because the aggregator produced the same empty facts for both and the runtime kept the previous network's resolver in both (found by the external review of main a4538593; `network.rs:87-91`, `live_dns.rs:242`, `runtime/mod.rs:875`): UNOBSERVED — no default network is named, or its link is not yet reported — keeps the resolver in use, as before, nothing built and no event; UNAVAILABLE — a default network is named and its link reported, and it names no resolver and no strict Private DNS — installs the empty resolver and reports `ResolverUnavailable` naming the network's lack, the path strict mode takes: names fail fast under the bounded retry policy, IP literals dial as before, and no query goes to the previous network's server. A resolver that outlives its network would send names off the device to a server the person has left, the class of leak this section forbids for every other DNS fact; keeping it is right only while the platform has said nothing. Strict mode still decides first, whatever servers are named. A reported default link's DNS facts are observed as reported, whether or not it has an address yet (p2p-network-dev-02's question, the same day): once the platform names a default and reports its link, the previous network is left, and its resolver is not kept for want of an address on the new one; a link that names resolvers and no address installs them, and lookups fail under the bounded policy until the link is routable, which is the ordinary state of a network coming up. The shape of the distinction in the view is the substrate's (p2p-network-dev-02, j46, with rust-ui-dev's aggregator half); owed by name: a view with addresses and no DNS after a plain one installs the empty resolver and emits the event, a no-default view after a plain one keeps it, and the aggregator yields unobserved for no default and for a lost default and unavailable for a default with addresses and nothing else. No search list: an operator's name is a FQDN resolved as given (ADR-0052 rule 2), and a network's search domains are not applied. When the facts differ from the last applied set the runtime rebuilds its resolver live, the Swarm untouched; lookups in flight finish on the old resolver; the address detector reads the address set only, so a DNS-only change is no network change. The §14 rule stands: the view carries local facts, never a network id, interface name or carrier fact, and the DNS facts never leave the device: not Identify, not the book, not a candidate, not telemetry; `RuntimeStatus.resolver` says only which source built the resolver (host | platform | private_dns_strict | none, in-process, §19), never a server address. Strict Private DNS fails closed: this build has no DNS-over-TLS, so with `private_dns` set the runtime installs an empty resolver and reports `ResolverUnavailable` naming strict mode; a named address then fails at dial as an ordinary lookup failure, retried under the bounded policy, and IP-literal addresses dial as before, which is why an Android-facing profile names its infrastructure peers by IP literal. Plain port-53 queries against the user's setting are refused by rule; a DoT resolver is a later decision with its own dependency and licence.

**A 2026-10-26 (a private-range address on no local network is not this node's address toward anyone; ADR-0052 rule 10, architect-cto's ruling GZCoord `01a17962-227c-711a-bec9-9067f142caef`, built by p2p-network-dev-02 with rust-ui-dev's bridge half).** The view names, beside its addresses, the subset the platform classifies as lying on NO LOCAL NETWORK: on Android, every address of a network whose transport is a carrier's, cellular or satellite, derived in the bridge from the network's capabilities — a Wi-Fi, Ethernet, USB, Bluetooth or VPN network is a local one, a hotspot's clients and a VPN's peers reaching its private address, and so is every other transport, Thread and Wi-Fi Aware among them, and one the bridge cannot classify (ADR-0052 rule 10) — so what crosses is the classification of an address and the rule above stands. The runtime acts on the PRIVATE-RANGE addresses of that subset (a carrier-assigned `10.x/32` on a phone's mobile-data interface, measured on the Pixel 2026-10-26): a listener bound on one is not advertised by Identify as a listen address — the runtime decides what Identify advertises, as it already decides what the crate learns — not offered to DCUtR as a candidate at any of `DCUTR.md` §6's offer sites, not shown by `own_addresses` (ADR-0062 decision 4), and no own private listener for ADR-0052 rule 3's test, so a phone on mobile data alone admits no far end's private candidate. It stays bound and in the known set: a dial, a reservation and the carrier NAT's public address, which AutoNAT confirms as any other, run over it; its departure is a network change as above and closes what ran from it. A global address on a cellular network is in the subset and untouched by the rule, since only its private-range members are acted on. A profile with no view — the desktop — classifies nothing and treats every private listener as local, as before; a desktop with a cellular modem is the recorded limit, bounded by ADR-0011's address-scoped failures. Owed by name: with a view carrying a local-network private address and a cellular one, the cellular one absent from the shown list, from the advertised set and from a CONNECT, and a far end's private candidate refused when the local-network one is withdrawn; the view's field is the substrate's to name.

**A 2026-10-27 (an address the view does not hold is on no local network; ADR-0052 rule 10, architect-cto's ruling GZCoord `01a17bbc-2556-7118-a091-5cabb77d70e1`, built by p2p-network-dev-02 on j82 with rust-ui-dev-01's bridge half).** The rule above read the view's classification alone, and the first Pixel row on the build carrying it (2026-10-27) listed both carrier addresses: the platform had reported neither carrier network to the bridge — one held in the background behind validated Wi-Fi, one the carrier's IMS network an app cannot request — so the view held Wi-Fi alone, while the listeners' source, which adds to the known set as this section says, bound both. So, while a view is present, the OFF-LOCAL set the four sites read is the view's classification PLUS every bound private-range address the view does not hold: the view is every network the platform lets the app use, and a network it withholds is one the app cannot use and no peer reaches it on, whichever reason the platform has. A view that later names the address lifts it, its departure drops it, and the two sources may arrive in either order to the same result; the listener stays bound and in the known set, and nothing above about the known set, the detector or the lift changes. A profile with no view is unchanged by the view rule. The bridge's listen admits every network the platform reports to the app, not only Internet-capable ones (`human-client-android.md` §Android network lifecycle); measured the same day (A 2026-10-27 (ii)), a Wi-Fi with no uplink carries the Internet capability unvalidated and was heard before, what the widening admits is a local-network-only network — the phone's own hotspot access point — which the platform reports only to an app targeting SDK 37, and a background network is never heard; at the app's target 36 the hotspot host's own address is the recorded limit, its cause named in rule 10. An address of this host in the shared address space, `100.64.0.0/10`, is in the off-local set with or without a view (rule 10, A 2026-10-27 (iii)): rule 2's floor refuses the range at every learn site, so no peer may dial such an address of this node and advertising it serves nobody, whoever numbered it; a peer's address in that space is a static entry of the configuration (ADR-0055 decision 5b). Pinned by `a_shared_address_space_listener_is_not_advertised_with_no_view` (`tests/connectivity/tests/network_change.rs`). Pinned since #474: a listener bound on a private address no view ever named, absent from the shown list and the advertised set and no own listener for rule 3, with the no-view control showing it (`a_private_address_no_view_holds_is_not_advertised_shown_or_counted`, `tests/connectivity/tests/network_change.rs`), and absent from a CONNECT (`a_private_address_no_view_holds_is_not_sent_in_a_connect`, `tests/connectivity/tests/dcutr.rs`); the lift once a view names the address on a local network is the detector's `a_bound_private_ip_no_view_holds_is_on_no_local_network_in_either_order` (`runtime/network_change.rs`).

**A 2026-10-25 (the keepalive covers relayed connections too, and a refusal of it is a missed liveness; architect-cto's ruling GZCoord `01a173cc-8454-7250-9cb8-52fbfd6b1fa9`, built by p2p-network-dev-01 on `test/j126-misbehaving-relay`).** Item 5's keepalive pinged relay control PEERS and nothing else, so a profile that DIALLED a peer over a circuit held no reservation on that circuit's relay and was pinged nowhere on that path: when the relay stopped under the circuit, the reserving end was told within the keepalive's bound while the dialling end kept the peer `Connected` and paid `DIRECT_TIMEOUT` on every send (`tests/security/tests/relay_double.rs`, measured as S21-07's limit a: not told in two minutes, five in one run). Two rules close that. **First, every RELAYED connection carries the keepalive, end to end.** A connection whose path is a circuit is pinged toward its data-plane peer by BOTH ends, at the same crate default interval as a control connection, and a missed liveness closes that connection exactly as a missed control ping closes a control one: the peer leaves `Connected` (`Disconnected` to the consumer, or `PeerPathChanged` where another path stands), and the retry scheduler owns the redial as for any closed data-plane connection. The unit is the CONNECTION, not the peer: a far peer that also holds a direct connection needs no ping there, and a relayed connection retired once a direct path is stable (`DCUTR.md` step 9) stops being pinged with its closing. End to end rather than toward the relay, because the dialling end holds no control relationship with the circuit's relay and a far peer dying behind a live relay is the same silence; one probe covers both. The ping's bytes count against the circuit's byte budget: about 15 KiB an hour at the defaults against `max_circuit_bytes` 64 MiB over `max_circuit_duration_ms` one hour (`profile-config`), a share of about 0.02 %; the profile admits any nonzero budget and sets no floor for it, so an operator's small budget shortens circuits by the ping's share, which is the operator's to know. **Second, a control peer that REFUSES the ping protocol is treated as a missed liveness**, at both ends. The crate's handler gives up for good the first time the other end refuses the protocol (`libp2p-ping` 0.48.0, `State::Inactive`), so a relay that does not speak ping was kept and never found dead (S21-07's limit b, measured once for five minutes): the client now closes the connection, which takes the reservation ladder exactly as a removal does, and reports the cause once by name (a relay that refuses the keepalive), and a relay sheds a reservation whose holder refuses ping the same way. A static relay so refusing stays configured, is asked at its ladder step and refused with that cause, so an operator sees why nothing reserves. Required, not preferred: the keepalive exists so a client never believes itself reachable through a relay it cannot reach, and a relay that can never be found dead is exactly the reachability claim that rule withdraws; a preference would keep it in the ladder as the last rung. No interoperability cost is accepted: this profile's relays answer ping on every handler already, and a bare relay that does not is a foreign deployment this profile declines to depend on. Until the build landed, both stood as limits on S21-07; with it, each became that row's test (`tests/security/tests/relay_double.rs`).

**A 2026-11-13 (one direct connection per data-plane peer is held past the idle timeout, and pinged; the owner's word of 2026-11-13 after the idle measurement, GZCoord `01a1d39c-4ddc-78d7-a949-cb79dfd6812a`, built by p2p-network-dev-01 on #657).** As the gap was found, no rule kept an idle data-plane connection: the Swarm's idle timeout is 60 s (`SubstrateConfig::idle_timeout`), and what held a connection between two profiles past it was a side effect of the pinned `libp2p-gossipsub` 0.50.0, whose handler parks one outbound stream on a peer's first connection (measured on main a04400b39, two daemons on loopback: one socket for 180 s with no client and no channel joined). A peer that cannot dial back — behind a NAT, or holding no address for this profile — reaches this profile over a connection this profile dialled and over nothing else, so that connection closing when idle left the peer unable to send until the next redial, and a dependency bump could have removed the stream with every check green. Two rules replace the side effect, and they go together. **First, a profile HOLDS one direct connection per data-plane peer.** For each peer it holds a direct connection carrying the data plane to, the runtime names one (`dialing::held_connections`), named again after every Swarm event that reaches settlement (`settle_outcome`, the only writer of what the choice reads), and that connection is kept whatever the idle timeout says. **The two ends must name the same one**, because a connection closes when either end's idle timeout closes it: two ends holding different connections hold none, each closing the one only the other held. Age does not agree between the ends — of two dials that cross, each end's oldest is its own — so the choice is first by who dialled, a fact both ends read alike: the connection dialled by the LOWER of the two peer ids (their text form compared, `TransportIdentity`'s order; the dialer role as libp2p reports it with its role override applied, `dialing::holds_dialer_role`, so a hole punch's connection, dialled at both ends, reads as dialer at exactly one), then the oldest, then the lower connection id. As first written on 2026-11-13 this paragraph said the oldest with the lower id breaking a tie; the review of #657 found the crossing-dials case and the rule was corrected before it landed. One limit stays, by name: two connections both dialled by the same end and established within one handshake of each other can still be ranked differently by age at the two ends, and the pair can then lose both to the idle timeout as two crossing dials did. The unit is the connection and there is one per peer: a peer's second direct connection is not held and idles out as before; a relayed connection is not held, being pinged end to end already (A 2026-10-25, above) and ended by its relay's limits; a connection to an infrastructure-only peer is not held, its retention being its origin's (ADR-0036). The hold retains and admits nothing: it applies to a connection the root gate and the trust classification already admitted as data-plane, and a peer that leaves the data plane has its connection closed as before. **Second, a held connection is PINGED, and a missed liveness closes it**, at the crate default interval and exactly as on a relay control connection: a held connection nothing tested would be kept after its path died — a NAT mapping expired, a carrier drop — with the peer still `Connected` and every send into it lost. The ping also refreshes the mapping a NAT keeps for the connection. After the close the peer leaves `Connected` and the redial is the discovery round's, for the side that holds a live candidate for the peer and allows it (a static-bootstrap entry never expires); on the other side, while it has never itself reached the peer by a dial of its own, a close alone starts nothing, whatever its book holds (read, not run: a route its own dial establishes is what the peer cache learns, never an Identify address, so with a cache provider configured that side's discovery round redials after later closes once one of its dials has connected). With no address for the peer it never dials, and a send from it with no connection is answered `PeerUnknown` at once. Once it has learned an address from the peer's Identify — one ADR-0052's boundary admits, a private one when it holds a private listener of that family; never an address in the shared address space, which Identify withholds and ADR-0052 rule 2 refuses — it still dials nothing until its client sends: that send dials the learned address once and is answered `PeerUnreachable` when the dial fails (§12), or `Timeout` when the request's deadline passes first (`contracts/LOCAL-IPC.md`), and the failed dial starts the retry schedule as any failed dial does, so from that send on this side redials the peer from its book. As first written on 2026-11-13 this sentence said "the side with no address never redials, and a send from it with no connection is answered at once"; the review of #665 raised the learned address and the measurement of the same day corrected it. Pinned by `the_side_with_no_address_never_dials_and_its_send_is_answered_peer_unknown_at_once`, `the_side_that_learned_an_address_dials_nothing_until_it_sends` and `the_side_that_learned_an_address_dials_it_on_a_send_and_retries` (`tests/automated-client/tests/two_hosts.rs`: two namespaces, the pair closed by the link's loss, this side's dials read from its log for 5 s after the close and 5 s after the link returns; the learned address there is unrouted, so its dial fails in milliseconds). A held data-plane peer that REFUSES the ping protocol is counted and kept, held with no liveness check, as a relayed data-plane peer is — while it is no relay control peer. The close on refusal stays the control peers' rule, and it reaches back: once such a peer becomes a control peer, a reservation in either direction, the refusal it already gave is a control peer's missed liveness, and the connection is closed and the refusal reported once. The keepalive remembers the refusal for that, because the crate's handler reports a refusal once and then gives up; before the review of #657 the given-up pinger hid it for good. The switch is `SubstrateConfig::hold_data_plane`: off for a bare substrate, on in every profile through the composition root (`translate.rs`), the embedded Android runtime included. Pinned by `exactly_one_direct_data_plane_connection_per_peer_is_held` and `both_ends_hold_the_same_connection_of_two_crossing_dials` (`runtime/dialing.rs`), `a_held_connection_outlives_the_idle_timeout_and_an_unheld_one_does_not`, `a_held_connection_whose_path_goes_silent_is_closed` `a_held_peer_that_refuses_ping_is_counted_and_kept` and `a_held_peer_that_refused_ping_is_closed_once_it_becomes_a_control_peer` (`crates/transport/libp2p/tests/relay_keepalive.rs`), `a_held_data_plane_connection_outlives_the_idle_timeout` against a far end that runs ping alone, so gossipsub's stream cannot be what holds it (`crates/transport/libp2p/tests/held_data_plane.rs`), and `an_idle_connection_the_far_host_cannot_dial_back_outlives_the_idle_timeout` (`tests/automated-client/tests/two_hosts.rs`), which passes with gossipsub present and so shows the property, not the mechanism. Two items this list carried as first written were closed on 2026-11-14 (p2p-network-dev-01, #672). The same-connection choice over two real Swarms is pinned by `two_runtimes_dialling_each_other_at_once_both_hold_the_lower_peers_dial` (`crates/transport/libp2p/tests/crossing_dials.rs`): both runtimes dial at once and both connections establish; past the ping interval the kernel's per-socket counters show each end pinging the lower peer's dial and the other dial silent. It is read from the wire because gossipsub's stream keeps both crossing connections open whatever the hold chose, and that both ends ping is read from a measured count of data segments, four per end against three with one pinger, a margin of one segment; that each end holds exactly one connection per peer stays the unit test's. And after a long outage the side with the static entry redials on its retry schedule, and the far daemon's return lifts nothing while the far end holds no entry for this side and so dials nothing itself. As measured on 2026-11-14, when the peer retry delay doubled from 30 s to a 300 s ceiling: with the far daemon down 480 s and the link up, that side's dials failed at 0, 31, 91, 211 and 451 s after the close, and the pair reconnected when the retry at the ceiling fell due, 272 s after the return (`after_a_long_outage_the_side_with_the_entry_reconnects_within_its_backoff` as the case was then named, now `after_a_long_outage_the_side_with_the_entry_reconnects_within_30_s_of_the_return`, `tests/automated-client/tests/two_hosts.rs`, ignored and run by hand: `tests/automated-client/runs/2026-11-14-long-outage.md`, two namespaces on one kernel). Whether a returned far daemon that does not dial this side may wait that long while both ends are up was asked of the owner on #673, and the answer came the same day: "no, 30 seconds maximum". Since A 2026-11-14 (§12; ADR-0011) the delay is never more than 30 s — as that amendment was written, 30 s at every attempt; since A 2026-11-17 (§12) the first five after the loss of a connection that held 30 s or more are 1, 2, 4, 8 and 16 s — so the side with the entry dials a returned far daemon within 30 s of its return, however long the outage. Run again on that code the same day (`tests/automated-client/runs/2026-11-14-long-outage-30s.md`), the same 480 s outage: sixteen dials 30 s apart through it, and the pair reconnected 0.96 s after the far daemon's return. That return landed just before a due retry, so the run shows the cadence and not the worst case; a return just after a failure is the case `reconnect.rs` pins (§12). Two cases this list had named since 2026-11-14 ran on 2026-11-16 (p2p-network-dev-01, #692), between the two namespaces of `tests/automated-client/tests/two_hosts.rs`, and an idle period past 180 s ran there too, on one kernel and not on two real hosts, so that item stays in the list below. Each ran beside a control, and none showed the runtime doing other than this section and ADR-0011 say. **A far end that returns and dials this side itself.** Both hosts hold an entry for the other; the far daemon is stopped while the link stays up, so no network addition lifts anything, until this side's `admin.peers.list` row holds the peer in the backoff its failed redial set; the far daemon then starts and dials this side. This side retains that inbound: it is connected before the backoff would have ended, its row, read once connected, carries no `backoff_until`, and its client's message lands at the far end over the far end's connection (`a_far_end_that_returns_and_dials_this_side_lifts_its_backoff`). That is §12's rule of A 2026-10-06 between two daemons, which until then the unit test alone held (`a_retained_inbound_lifts_the_peers_backoff_and_a_refused_one_does_not`, `runtime/dialing.rs`). The control is the same return by a far end that holds no entry and so dials nothing: this side's row keeps the same backoff and the pair stays apart until a second before it ends, and the pair reconnects no later than 2 s after that end, at this side's retry (`a_far_end_that_returns_without_dialling_lifts_nothing_and_waits_for_the_retry`), so what lifted the backoff was the far end's dial and not its return. "The same backoff" is read within 50 ms: the row reports a monotonic deadline on the wall clock, converted at each read, and two reads of one backoff were measured 1 ms apart. With `record_inbound_retained` taken out of `settle_established_inbound` (`runtime/dialing.rs`), the two cases in which the far end dials, `a_far_end_that_returns_and_dials_this_side_lifts_its_backoff` and the next case's `a_far_end_that_returns_on_another_address_and_dials_this_side_is_reached`, both failed at the backoff assertion, connected with the backoff still standing (run by p2p-network-dev-01 on 0ebb3c481 and reverted; reported in #692's description, with no record under `tests/automated-client/runs/`). **A far end that returns on another address.** The same, the far daemon returning on another port: this side's entry still names the old one, and Identify withholds the overlay's `100.64.0.0/10` address, so this side holds no route to the new one. The far end's dial is retained, the backoff lifted, and a message goes each way over it (`a_far_end_that_returns_on_another_address_and_dials_this_side_is_reached`). The control is a far end that moved and holds no entry: this side's retry dials the address its entry names and fails, the failed dial counted as the reading that it was trying, and the pair is still apart 5 s past that retry (`a_far_end_that_returns_on_another_address_without_dialling_is_never_reached`). That is the deployment's limit and not a defect: a far end that moves and dials nothing is reached only once this side's entry names its new address. **An idle period past 180 s.** 200 s with no client and no channel on either host, only this side holding an entry, both ends' peer lists read every quarter second and neither end logging a close; then the far host's message landed over the connection this side dialled (`an_idle_connection_the_far_host_cannot_dial_back_outlives_three_minutes_idle`, ignored and run by hand: `tests/automated-client/runs/2026-11-16-idle-200s.md`, 201.41 s). It shares its body with the 75 s case, and both now end with the control for their reading: the link deleted, and both ends log the `peer disconnected` line whose absence the idle watch reads. Like the 75 s case it passes with gossipsub present, and so shows the property, not the mechanism. **The side that learned an address (2026-11-19).** The four items this list had named since 2026-11-13 ran on 2026-11-19 (p2p-network-dev-02, #732; `tests/automated-client/runs/2026-11-19-learned-address.md`), between the same two namespaces: the far side alone holds an entry, this side learns the far side's private address from its Identify, and the pair is closed by the link's loss. *A learned address the network drops silently.* This side's send dials it and is answered at the 10 s horizon and not sooner, `Timeout` or `PeerUnreachable`: the request's deadline (`contracts/LOCAL-IPC.md`), the held send's horizon (`SEND_DIAL_HORIZON_MS`) and the dial's handshake timeout are each 10 s and start within milliseconds of each other, so which of them answers is a race and either answer is the rule. Measured 10.002 s to 10.009 s after the send over three runs, `Timeout` in two and `PeerUnreachable` in one, the drop rule's packet count showing that the dial reached the address (`a_send_to_a_learned_address_the_network_drops_is_answered_at_the_send_horizon`, which takes either answer at no less than 10 s and under 12 s). *A learned address that is routed.* The send's dial connects, and the message is accepted by the far endpoint and lands at its client, 30 to 173 ms after the send over three runs: the send reconnects the pair over the one route this side's book holds (`a_send_to_a_learned_address_that_is_routed_reconnects_the_pair`). *How long a learned entry lives.* The address book gives an entry no age at which it leaves. It leaves in five ways (`crates/transport/runtime/src/connection_manager.rs`): an operator's removal (`forget_address`); a permanent dial failure (`record_permanent_failure`, `hand_over`); eviction when the peer's book is full, failed and quarantined entries first (`learn_address`, `DEFAULT_MAX_ADDRESSES_PER_PEER`); its peer's retirement from trust, once more than `MAX_RETIRED_BOOK_PEERS` retired peers are kept; and the daemon's restart, the book being held in memory. The prune past `DEFAULT_IDLE_TTL_MS` spares a book entry's state (`a_book_entrys_state_is_never_pruned_apart_from_it`). Measured: this side's book still held what the first connection's Identify taught it 722 s later, through a close, two 360 s watches, a reconnect whose Identify no longer advertised that address, and a second close. *A watch longer than 5 s.* This side dialled nothing in 360 s after the close and nothing in 360 s after the link returned, and scheduled no retry, each watch being longer than the retry ceiling, the idle timeout and Identify's interval: the 5 s watch of the case above was not too short to see a timer-driven dial (`the_side_that_learned_an_address_dials_nothing_through_a_long_watch_and_keeps_it`, ignored and run by hand). The drop case and the routed case each failed under its own mutation, the drop turned into an accept and the route removed. Not proved, by name: a real NAT's mapping expiring or a carrier drop (a silent path is a far end that stops answering); a return just after a failure late in a long outage, between two daemons (`reconnect.rs` pins it in one process, and the control of 2026-11-16 above between two daemons after the first failure); a far end that returns on another IP address (the run of 2026-11-16 moved its port: the overlay's /30 has two host addresses, one per end); an idle period past 180 s on two real hosts (the 200 s ran between two namespaces on one kernel, a path with no NAT mapping, firewall or middlebox that could expire an idle flow and no real latency or loss, and 200 s is not the hours a fleet host sits idle); on the side that learned an address, a drop on a real path (the run of 2026-11-19 dropped by a filter in that side's own namespace, on one kernel, not by a middlebox or a NAT's mapping), which of the three 10 s timers answers the send, a learned entry held for the hours a fleet host holds one (722 s ran; that the entry has no age limit is read from the code and has no test of its own), and a restart forgetting what was learned (read, not run); and the cost on a phone beyond one measurement — it was measured on 2026-11-17 and 2026-11-18 (`apps/human-android/device-runs/2026-11-17-pixel-9a-samsung-a40-hold-ping-cost.md`; the debug build of `8b6b1d35b`, Wi-Fi, one held peer, one 3 h window of each): under Stay reachable a Pixel 9a (Android 17) idle with its screen off kept the one held direct connection through 2 h 54 min of deep Doze at the 15 s interval with no missed liveness, with 1822 more kernel wakeups and 32 to 60 mAh more drawn than with no peer online, according to which of the phone's three discharge counters is read, a difference that one pair of windows on different days does not attribute to the ping alone; under foreground-only, the default, there is no foreground service, so with the screen off nothing is held and the hold costs nothing; on a Samsung A40 (Android 11) the vendor's power manager froze the app's process in Doze despite its foreground service, so it held no connection while the screen was off and the app frozen, connecting only in thaws and while in use, and no idle cost was measured there (the plan's §20 closing record carries that limit by name). The interval stays 15 s on a phone as on every profile. Still not measured, and owed before a release note calls the phone's idle cost known beyond that one figure: more than one held peer, a relayed connection, a cellular path, a second window of each condition, and the release build; the cost of redialling each absent contact every 30 s (§12, A 2026-11-14) is not measured either, and is carried beside it.

## 15. Address registry and Identify wiring

Rust Identify is treated as an explicit integration source, not magical plumbing.

The address registry stores each address with:

```text
address
path_kind
discovery/source provenance
reachability evidence class
observed_at
expires_at?
relay_peer?
```

Advertisement policy:

- verified public direct: eligible for Internet Identify advertisement;
- active relay reservation: eligible until reservation expiry/closure;
- LAN/private address: eligible only under local/LAN policy, never labeled Internet verified;
- unverified observed public address: diagnostic/candidate only by default.

Identify observations feed:

- peer address book;
- relay/AutoNAT server protocol capability observations;
- Kademlia capability observation where already designed;
- diagnostics.

Identify does not grant trust or infrastructure authorization.

## 16. Interaction with Kademlia

Kademlia remains peer-routing discovery, not NAT traversal.

- Kademlia may help learn addresses of trusted data-plane peers.
- It may not publish/consume provider records for relay service.
- Infrastructure-only relay/probe peers are not inserted into v1 Kademlia routing tables under `routing_peer_policy=data-plane-trusted`.
- EndpointId/ChannelId/recovery/human metadata never enter the DHT.
- A Kademlia-returned address still needs ConnectionManager path/trust admission.

Phase 9 therefore does not weaken the Kademlia trust separation established by ADR-0009/0034.

## 17. Interaction with Model B endpoints

Reachability works entirely below endpoint routing:

```text
(PeerId B, <EndpointId of B's endpoint whose alias is human>)
       |
       v
ConnectionManager selects direct or relay path to PeerId B
       |
       v
/direct/3.0.0 carries the EndpointId of the endpoint whose alias is human
```

A relay does not see or authorize local EndpointRegistry leases as a transport policy principal. Endpoint-specific authorization still evaluates the authenticated remote data-plane PeerId after connection establishment.

## 18. Interaction with GossipSub

GossipSub uses whatever admitted connection path exists between data-plane peers. Infrastructure-only relay/probe control connections are excluded/blacklisted.

A relayed data-plane connection still participates as a connection to the actual trusted remote PeerId. Relay metadata visibility does not change ADR-0014: relay transport is end-to-end encrypted, while trusted GossipSub forwarding peers can read plaintext application payloads because they are actual data-plane peers.

## 19. Transport-visible status

Backend details are normalized into:

```text
ConnectivitySummary {
  direct_inbound: unknown | verified_public | not_verified,
  relay_inbound: unavailable | partial | ready,
  active_relay_reservations: u16,
  target_relay_reservations: u16,
  active_relayed_peer_paths: u16,
  hole_punch_inflight: u16,
  preferred_path_policy: direct_first,
  updated_at,
}
```

This is operational status. A resolver source (A 2026-10-14) is reported in-process only, as `RuntimeStatus.resolver`: `host` (the configuration read once at start), `platform` (the view's nameservers), `private_dns_strict` (no name resolves in this build) or `none`; never a server address. It is not a field of `ConnectivitySummary`: the active schema (`connectivity-summary.schema.json`) refuses it, and it joins the summary only when that contract is next revised, with its version. It does not expose raw relay/probe peer lists to Claude by default.

**Per-peer gate state (A 2026-10-06).** The dial gate's state per peer is reported by a new administrative method, `admin.peers.list` (IPC 2.2, `LOCAL-IPC.md` §Method catalogue; the `admin.status` capability, admin socket only; paged like `admin.trust.list` — `{after?: peer-id}` in, `{peers: [...], next?}` out, at most 512 rows a page (`MAX_PEER_PAGE_ROWS`, ruled 2026-10-07: a row is larger than a trust-list row and 1024 overflow the IPC body ceiling; `LOCAL-IPC.md`), ordered by canonical peer id — its schemas landing `approved` with the implementing batch and their Rust mirror), and in process by `Diagnostics`; it is bounded by the admission set's size (`MAX_ALLOWED_PEERS`; A 2026-11-24: the set the gate admits, the operator's list and every endpoint's overlay set together, ADR-0028 A 2026-10-28, where this text said the trust allowlist while the node held one list), one row per peer the gate has state for: `{peer, connected, backoff_until?, quarantined_until?, last_outcome?}` — `backoff_until` the peer's dial backoff; `quarantined_until` present only when every known path of the peer is quarantined, the earliest release among them (quarantine is per address, §3); `last_outcome` a bounded class (`connected | dial_failed | identity_mismatch | denied`), absent until the peer's first dial or connection since the daemon started (a peer of the admission set never seen has a row with none, 2026-10-06) — never an address. `refused` and `timeout` were listed when the row was decided and fold into `dial_failed` (2026-10-06, measured on #208): on the pinned libp2p the socket's `io::Error` sits inside the builder's composed `either::Either`, whose `source()` skips it and whose type parameters depend on the transports compiled in, so no structural read reaches the kind, and reading it from the error's text is what the class exists to refuse; they become classes of their own only when the library exposes the kind, and the `peer-list` schema's enum follows this set. It is the operator's surface for "why can B not reach A"; the human client's display stays normalized (`human-client-ui.md` §7). Transitions are also logged under `interweave::connectivity` (`observability.md` §Mandatory reachability observability, "Connectivity lines").

## 20. Health semantics

Reachability component:

- `healthy`: direct verified-public **or** relay target satisfied; outbound connectivity usable;
- `degraded`: transport still usable but direct unverified and relay target only partially met, or AutoNAT evidence stale, or relay failover reduced;
- `unavailable`: no usable outbound path/control connectivity and no active direct/relay data-plane path.

Aggregate transport may remain degraded rather than unavailable when already-connected peers continue to work.

AutoNAT-server or relay-server role health is reported separately from client reachability. A relay server at capacity is degraded for server service but does not necessarily make its own application transport unavailable.

## 21. Failure semantics

| Failure | Required behavior |
|---|---|
| no AutoNAT servers | direct state unknown; maintain relay target; degraded diagnostic |
| contradictory AutoNAT evidence | keep bounded hysteresis, expire old evidence, do not flap trust |
| all relay reservations denied/full | bounded backoff; direct connections still usable; reachability degraded |
| one of two relays fails | keep remaining path, replace failed reservation with another eligible relay |
| all relays fail while direct private | inbound reachability degraded/unavailable; no identity change/mailbox |
| DCUtR fails | keep relay path; cooldown before retry |
| DCUtR succeeds | prefer new direct path after stability period; retire redundant relay peer connection safely |
| relay circuit closes mid direct send | ordinary request-response failure/cancellation semantics; caller may retry |
| network interface changes | invalidate stale evidence/addresses, re-probe/reconcile, preserve PeerId |
| infra peer sends app protocol | deny/exclude; do not promote to data-plane trust |
| relay source is trusted but relayed remote is not | reject remote data-plane connection |

## 22. Resource limits

Reachability-specific defaults are summarized in `docs/architecture/resource-limits.md` and configuration schema. No queue, probe set, reservation set, or hole-punch set is unbounded.

Client defaults:

- AutoNAT probes inflight: the crate's 10 per connection, not configurable;
- AutoNAT distinct confirmations: 2;
- relay reservations private/unknown: 2;
- relay reservations public: 1;
- max relay reservations: 4;
- active relay path per remote peer: 1;
- DCUtR inflight global: 4;
- DCUtR inflight/peer: 1;
- DCUtR cooldown: 5 min;
- total libp2p connections: 384 default / 4096 ceiling;
- connections to one remote PeerId: 3 default / 8 ceiling to allow bounded direct+relay transition.

Relay-server defaults are in section 9.

## 23. Security model

### Relay

A relay can:

- know source/destination/relay PeerIds and path use;
- observe timing, volume, circuit lifetime;
- refuse reservations/circuits;
- drop/degrade availability.

It must not be treated as able to authorize an endpoint or application peer. End-peer libp2p security authenticates the remote application PeerId. Relay traffic is expected to remain end-to-end encrypted by the libp2p secure connection.

### AutoNAT

An authorized probe server can lie about reachability or selectively fail probes. Multiple distinct observations reduce single-server influence but do not provide Byzantine consensus. Results never grant data-plane or infrastructure authorization.

### DCUtR

Hole punching reveals/uses candidate network addresses between already-authorized remote application peers. It increases metadata exposure but does not create application trust.

### Infrastructure connection class

Infrastructure-only authorization is intentionally narrower than `trust.allowed_peers`. A compromised relay/probe server therefore should not receive broadcast plaintext or direct application payloads through the local data plane.

## 24. Observability

Required bounded diagnostics:

- `direct_inbound_state` and state transitions;
- tested-address counts without raw public labels in metrics;
- AutoNAT probes succeeded/failed and re-tests by bounded reason (a client-side timeout is not observable: the crate reports it as no event);
- distinct evidence-server count;
- relay candidates/active reservations/target;
- reservation accepted/renewed/denied/closed/backoff;
- relayed peer paths established/closed;
- relay server reservation/circuit utilization and denials;
- DCUtR attempts/success/failure/cooldown;
- path chosen: direct vs relay;
- direct-upgrade stable/retired relay path events;
- dial origin including reachability behaviours;
- infrastructure-only protocol admission denials.

Raw PeerIds/multiaddrs remain local-admin/redactable diagnostics, not unbounded metric labels.

## 25. Required integration tests

At minimum:

1. two directly reachable public peers verify direct reachability and still maintain configured warm relay policy;
2. private peer obtains two reservations and is dialable through either relay;
3. one relay disappears and replacement/failover restores target without PeerId change;
4. private-to-private peers communicate through relay when hole punching fails;
5. eligible private peers upgrade relayed connection with DCUtR and subsequently prefer direct;
6. DCUtR failure leaves relay messaging intact;
7. AutoNAT evidence requires distinct authorized servers and expires correctly;
8. stale/removed listener address loses verified status;
9. infrastructure-only relay cannot receive/send GossipSub/direct/endpoint-directory/Kademlia data-plane traffic;
10. relayed inbound untrusted application PeerId is denied even through authorized relay;
11. relay-derived listen address disappears immediately when reservation closes;
12. direct/relay race obeys root dial limits/backoff and records origin;
13. network change invalidates evidence and raises reservation target without changing PeerId;
14. relay server resource limits deny excess reservations/circuits without unbounded state;
15. server and bootstrap co-location does not make bootstrap authoritative;
16. Model-B direct EndpointId routing is identical on direct and relayed connections;
17. GossipSub broadcast works over admitted relayed data-plane connection without adding relay infrastructure peer to the mesh;
18. application operation timeout/failure semantics remain transport-v2 compliant during path failure;
19. runtime infrastructure-only/data-plane class transition reconciles GossipSub/Kademlia/application state atomically or closes/reopens the connection before privilege changes;
20. a Relay v2 circuit whose far end IS an infrastructure-only peer is refused, and a DCUtR hole punch toward such a peer is refused, while a reservation with that same peer and a circuit *through* it toward a trusted destination are both admitted — the pair is the assertion, since either half alone passes for a gate that refuses everything or one that refuses nothing (ADR-0036 Amendment 2026-09-03; §4's matrix, §11's origin split).

## 26. SPIKE-004 release gate

SPIKE-004 must validate the actual rust-libp2p dependency selected for production:

- AutoNAT v2 client/server event/API behavior and server-selection control;
- Circuit Relay v2 reservation lifecycle and address generation;
- relay client transport + Noise/Yamux + direct/GossipSub over relayed connection;
- DCUtR success/failure events and connection coexistence;
- root dial-gate visibility for behaviour-originated AutoNAT/relay/DCUtR dials;
- protocol-admission enforcement for infrastructure-only peers, especially GossipSub exclusion;
- direct-vs-relay racing/cancellation semantics;
- network-change behavior;
- resource/bandwidth costs under target defaults.

Failure blocks standard-v1 release or triggers a new ADR. It no longer authorizes removing Phase 9 from the standard product.

### Phase A (2026-09-01): what this gate has and has not received

SPIKE-004 ran in two phases; phase A closed 2026-09-01 and phase B by the record of 2026-09-26 (SPIKES.md's closing record, effective on its landing), with four owner-deferred limits named. Phase A is loopback on one machine; the verdict and its findings are in [`SPIKES.md`](../../roadmap/SPIKES.md) and the record is [`spikes/spike-004/`](../../../spikes/spike-004/README.md). Against the nine items above (two of them split — the second because reservation obtain and address generation are answered while refresh and expiry are not, and the third because the relayed transport is answered while the data-plane protocols over it are not):

- **answered by phase A**: AutoNAT v2 client/server event and API behaviour with per-scenario server selection; Circuit Relay v2 reservation lifecycle for obtain, multi-relay hold and withdrawal-on-loss, with address generation; the relay client transport over Noise/Yamux to a completed circuit; DCUtR success events and connection coexistence; root dial-gate visibility for every behaviour-originated AutoNAT, relay and DCUtR dial.
- **not answered, and not by loopback**: reservation refresh and expiry (the crate's default reservation lasts an hour); DCUtR failure and its cooldown (a loopback punch succeeds); direct-versus-relay racing and cancellation semantics (never exercised); network-change behaviour; resource and bandwidth cost under target defaults.
- **not answered, and blocked on this stage's own work rather than on the environment**: `direct`/GossipSub over a relayed connection, and protocol-admission enforcement for infrastructure-only peers including GossipSub exclusion. The phase-A harness carries Identify plus the three connectivity behaviours and no data-plane behaviour at all, so it can say which control protocols such a peer advertises and nothing about which are withheld. That evidence needs the composed `SubstrateBehaviour`, which is §4's exclusion work itself.

**This gate is therefore not met**, and phase B — the real-NAT matrix — is required before it can be.
