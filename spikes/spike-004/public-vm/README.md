<!-- SPDX-License-Identifier: Apache-2.0 -->
# SPIKE-004 — the public-VM row, 2026-12-05

Phase B (`../phase-b/`) carried "the public VM" as a named limit: no
relay in that matrix had a public address. This directory is the run
that row asked for, made possible by ADR-0035's section "A relay server
on an operator-declared address" (#796, d1a20e3b9), and the owner's
word of 2026-11-29 for it: SPIKE-004's public-VM row on a second host,
with the relay and AutoNAT server roles on, as a throwaway account,
removed afterwards. The word does not make that host a standing relay.

What the row is worth to the plan, and whether it discharges the
limit, is the stage record's (the plan's §14), not this file's. This
file says what ran, what each window showed, and what was not
measured.

**No address, port or host name is in this directory.** Every
transcript was redacted by placeholder before it was committed:
`<RELAY-PUBLIC-IP>`, `<RELAY-PORT>`, `<CLIENT-HOST-LAN-IP>`,
`<relay-host>`, `<client-host>`, `<throwaway-account>`,
`<host-operator>`, `<client-account>`, and `<kit>` for the first
host's directory of binaries and profiles; a home directory is shown
as `~` and a runtime directory as `$XDG_RUNTIME_DIR`, including in
lines a command printed with the path expanded. PeerIds are kept: they are public, they tie the
transcripts together, and the relay's key was minted on the second
host and deleted with the account's profile.

## What ran

| | |
|---|---|
| Binaries | `transport-daemon` and `transportctl`, release build of main `a304c9700` (`transport-daemon 0.4.0+a304c9700f15`), debuginfo stripped (the version line is in `SESSION-NOTES-2026-12-05.log`; the relay host checked both files against the first host's SHA256SUMS, by its operator's REPLY, not in a transcript). Between that commit and the main this record lands on, `crates/transport/libp2p` and `third_party/` are unchanged; `Cargo.lock`'s one version move is `pin-project-lite` 0.2.17 to 0.2.19. |
| Relay | Profile `spike004` on the second host, a VM with one TCP port forwarded from a public IPv4 address (the forward checked from outside by fabric-coordinator before the run, by its own message; not in a transcript). Relay server and AutoNAT server on, listening on that port, `infrastructure.allowed_peers` = the client and the dialer. Its key was minted there by `identity init`, by the operator's REPLY; the transcripts show only that every start ran as the PeerId the configs name. Run by the host's operator as a transient user unit, confined to one directory by `XDG_*`. |
| Client | `s4client` on the first host, behind its NAT: `static_relays` and AutoNAT `static_servers` = the relay's public address (`required_distinct_successes: 1`), trusts the dialer. |
| Dialer | `s4dialer` on the first host: its only route to the client is the circuit address through the relay (a `static-bootstrap` entry), trusts the client. |
| Transport | TCP only. |

Configurations as run: `config/` (the two relay configs differ only in
`declared_addresses`). The scripts that drove the first host's side
(start, read, stop) are not committed: they are a few lines of
`transportctl` calls bound to one account's paths; every read they
took is in the transcripts verbatim, and the `ss` filter of each socket
read is in `SESSION-NOTES-2026-12-05.log`.

## The windows

**Window A, the control (10:11Z–10:22Z).** The relay with
`declared_addresses: []`: nothing declared, nothing verified.
`REPRODUCTION-2026-12-05-window-A.log`.
- Relay: `relay_server.hop_offered: false`, `served: []`.
- Both client and dialer held an established TCP connection to the
  relay's public forward (`SESSION-NOTES-2026-12-05.log`), so the relay
  was reached: what follows is the gate, not an unreachable port.
- Client: `active_relay_reservations: 0` of target 1,
  `relay_inbound: unavailable`, through two reads six minutes apart.
- Dialer: the circuit to the client ended `last_outcome: "denied"`,
  retried under `PeerBackoff`, denied again.

**Window B, declared (10:22Z–19:16Z).** The same relay, stopped and
restarted with `declared_addresses` = its forward.
`REPRODUCTION-2026-12-05-window-B.log`, `…-window-B2.log`.
- Relay: `hop_offered: true`, `served: [{ address: <the forward>,
  source: "declared", withheld: false }]` from its first read to its
  last, nine hours on; its own `direct_inbound` stayed `unknown`
  throughout.
- Pair 1 (client and dialer listening on `0.0.0.0`): the client
  reserved (`relay_inbound: ready`, 1 active) and its reservation
  carried the relay's declared address (`relay_circuit
  /ip4/<RELAY-PUBLIC-IP>/tcp/<RELAY-PORT>/p2p/<relay>/p2p-circuit/…`);
  the dialer, whose only address for the client was that circuit,
  connected. At the first read (10:25:28Z) the peers were connected
  with `active_relayed_peer_paths: 0`; a console read about ten seconds
  later found a direct TCP connection between the two daemons on the
  same host (the first read's `ss` filter matched the relay's port only,
  the console read's the peers' ports). The upgrade is attributed to
  DCUtR; no line logs it. Either way it is no evidence of hole
  punching, and it hid the circuit. DCUtR has no off switch
  (`dcutr.enabled: literal[true]`), so:
- Pair 2, the same identities listening on `127.0.0.1` only (ADR-0052
  refuses a loopback address learned from a peer, so DCUtR had nothing
  to punch to): client reserved, dialer connected, **both
  `active_relayed_peer_paths: 1`, and no socket between them** — each
  daemon's one TCP connection is to the relay's forward, in reads whose
  `ss` filter matched the relay's port and both peers' listen ports.
  Read at +2 min, +9 min and +8 h 50 min: reservation, relayed paths and
  sockets unchanged; the dialer's hole punch went in flight once and
  ended; `direct_inbound` moved from `not_verified` to `unknown` on both
  peers by the last read (below).
- At the relay's stop (19:16:13Z) both peers reported the loss at
  once: reservations 0, relayed paths 0, `relay_inbound: unavailable`,
  `last_seen` at the stop.

Cleanup, confirmed by the host's operator in the final transcript: unit
inactive, both profile sockets gone, the profile's directory and the
handover directory removed. On the first host the client and dialer
were stopped and no `s4` socket was left (`SESSION-NOTES-2026-12-05.log`); their profiles stay in the
first host's account, outside the repository.

## ADR-0035's five rules, against this run

| Rule | Here |
|---|---|
| 1. Declared only with the server role on, port compared, IP not | Exercised on its accepting side only: a declaration whose IP is the forward's and whose port is the listen port was accepted. The refusals are not exercised here; they are the tests #796 added. |
| 2. Served: hop offered while held, a reservation carries it; never verified-public evidence; status names it declared | **Measured**: hop offered in B and not in A, the only difference the declaration; the reservation's circuit address is the declared one; the relay's `direct_inbound` stayed `unknown` for nine hours; status said `source: "declared"`. |
| 3. Advertises nothing by itself | **Not measured.** The client and dialer were given the relay's address by configuration, so nothing here could tell whether the relay advertised it. |
| 4. Withheld on its own fresh failure evidence while not verified | **Not exercised**: the relay's AutoNAT client (always on) had no eligible server, since it dialled no peer offering the server protocol (AUTONAT.md §3), and no outside probe server exists for it, so no evidence about the declared address existed to withhold on. `withheld: false` throughout is the absence of evidence, not a test of the rule. |
| 5. No admission change | **Not measured.** No unauthorized peer was tried, and the relay records no per-peer count, so nothing shows who else asked during nine hours on a public port, or what they were answered. |

## What was not measured

- **UDP and QUIC.** Only a TCP forward existed; nothing was probed over
  UDP.
- **IPv6.** The forward was IPv4 only.
- **Hole punching across NATs.** Client and dialer shared one host and
  one egress, so pair 1's direct upgrade is same-host and pair 2 is
  built to refuse it. The wild hole-punch rate stays the phase-B
  deferral it was.
- **AutoNAT, positively.** No public-addressed peer asked the relay's
  AutoNAT server, so its `verified` side was never reached. Both peers
  on the first host (behind NAT) asked: the client by its
  `static_servers`, the dialer with no `autonat` block, its client being always on
  (`autonat.client.enabled: literal[true]` in the config schema), because
  the crate asks any connection this profile dialled whose remote
  advertises the server protocol (AUTONAT.md §3), and the dialer
  dialled the relay. The relay's log names no peer, so its asks cannot
  be split between the two. It holds
  `libp2p_autonat::v2::server::handler::dial_request: inbound request
  handle timed out` warnings (10 s, the crate's bound), ten in window A
  and eighteen in window B, in pairs at growing gaps, the last at
  10:41:13Z. The client read `direct_inbound: not_verified` through the
  first two pair-2 reads and `unknown` at the third (19:16:09Z), its
  evidence aged past the 15-minute lifetime. A NAT'd client failing is
  what should happen, but without a positive control it cannot be told
  from a server that fails everyone.
- **Why the AutoNAT asks stopped.** AUTONAT.md §4 (Amendment
  2026-11-14) re-tests a failed candidate at 30 s doubling to at most
  5 minutes, with no end; the relay logged no ask for the last 8.5
  hours. Either both peers stopped asking, or later asks failed in a
  way the server does not log. Not investigated; a follow-up, and no
  defect is claimed here.
- **A wrong or stale declaration** (ADR-0035's Security implications):
  not tried.
- **Application traffic.** Connections only; no direct message was sent
  over the circuit.
- **Two independent relays, carrier NAT, interface change**: out of
  this row.
- The relay's own counters for circuits served: `admin.status` has
  none; that the circuit ran through it is read from the two peers'
  `active_relayed_peer_paths` and their sockets.

## Transcripts

- `REPRODUCTION-2026-12-05-window-A.log` — the relay's start and first
  read as its operator sent them, then the first host's reads and logs.
- `REPRODUCTION-2026-12-05-window-B.log` — window A's second relay read,
  the swap and window B's first relay read; pair 1's reads and logs.
- `REPRODUCTION-2026-12-05-window-B2.log` — pair 2's four reads and
  logs; the relay's final read, stop and removal.
- `SESSION-NOTES-2026-12-05.log` — reads taken at the console and not
  saved by the reader, copied verbatim: window A's sockets and peer
  lists, pair 1's direct socket and addresses, each socket read's `ss`
  filter, the binary's version line and the first host's socket check
  after the stop.

The run is not reproducible from this directory alone: it needs a host
with a forwarded public port, and its address is not here by design.
On such a host: put the two binaries of the pinned build and
`config/relay-window-A.yaml` (then `-B.yaml`) in a profile named
`spike004` with the placeholders filled in, mint its key with
`transportctl --profile spike004 identity init`, and run the client and
dialer configs against it from a host behind NAT.
