<!-- SPDX-License-Identifier: Apache-2.0 -->
# Kademlia between real hosts, run 2027-01-01

architect-cto asked (REQUEST 01a270e4, j178, on the owner's word of 2026-12-13) for one run of Kademlia between
real hosts before ADR-0034 rule 7's gate is put to the owner: a server-mode seed on a host with a public address,
two client-mode nodes on other hosts, every Kademlia entry stating `enabled: true`, the three trusting each other,
the clients given the seed alone, read through `admin.status`'s `kademlia` block at IPC 3.1. The run does not pass
the gate and does not move the refusal of an implied `enabled`; it is the record the gate is put from.

It ran once, 17:24Z to 18:36Z, in the window the owner opened on fabric-h2 for that day (architect-cto's DECISION
01a2d088). The seed's host address is written `<SEED_PUBLIC_IPV4>` throughout: its operator released it for the run
and asked that it stay out of anything public.

## The build

One archive for all three nodes: `interweave-0.5.0-x86_64-unknown-linux-gnu.tar.gz` from the release workflow's
dry run 53118672376 (a `workflow_dispatch` on `main`; nothing signed or published), built in the glibc 2.35 image
and run there by the workflow's `linux-run` job. sha256
`5a0e27544e2d5e2be2453ca2a8696d960b612dd83b3a57bd32080d65f5d4babb`, checked before unpacking on both hosts. The
commit is `main` at **`2679f57ee2b000a969beab94096cbc6244c0db39`**, which holds #905 (the `kademlia` block at
IPC 3.1); `transportctl --version` and `transport-daemon --version` print `0.5.0+2679f57ee2b0` on both hosts.

## Hosts and what they allow

| node | host | login | network |
|---|---|---|---|
| seed, `mode: server` | fabric-h2 | `fabric-probe-h2`, placed by fabric-h2's operator, started by the owner | public TCP 47199 forwarded 1:1 to the host (the same port, the source address kept); TCP only, UDP never measured |
| c1, `mode: client` | develop-qzapp | `p2p-network-dev-02` | a VM behind NAT, no inbound; TCP 47291 on its private address |
| c2, `mode: client` | develop-qzapp | `p2p-network-dev-02` | the same VM, TCP 47292 |

**Limit carried by name (accepted by architect-cto, 2026-12-13):** both clients are one host behind one NAT, with
one egress address. The run shows discovery through the seed, not two NATs meeting. No relay exists in the
topology.

Each node is one profile in its own XDG tree, its node key minted by `transportctl identity init` on its own host
(throwaway keys, removed with the run). Each phase of each node was a fresh daemon start; `admin.status` was read
with `transportctl status --json` every 15 s, and on the clients `peers list --json` with it.

## The profiles

The seed's `config.yaml` as fabric-h2's operator read it back at the end, verbatim but for one annotation: the
read-back holds the Kademlia entry's `enabled: false` of phase 2, shown here as the `true` of phase 1 with the
phase-2 value in a comment (the script set it, and changed nothing else):

```yaml
schema_version: 2
profile: { name: j178-seed }
transport:
  backend: libp2p
  listen:
    addresses: ["/ip4/0.0.0.0/tcp/47199"]
  connectivity:
    required: true
    infrastructure: { allowed_peers: [] }
    autonat:
      version: 2
      client: { enabled: true, static_servers: [], use_authorized_identify_servers: true }
      server: { enabled: false }
    relay:
      client: { enabled: true, static_relays: [] }
      server: { enabled: false }
    dcutr: { enabled: true }
identity: {}
trust:
  policy: static-allowlist
  allowed_peers: ["12D3KooWLD364Cvx3AyisPQousJQyEfA8KyHFXeJR8pPRL1np2uQ", "12D3KooWPKUerMiEnMm1brdwQJBh3AieopLrJQW39Uo4NXr2oXUm"]
endpoints:
  registration_policy: configured-only
  entries: []
discovery:
  providers:
    - type: peer-cache
      enabled: true
      priority: 10
      config: { ttl: 7d, max_entries: 1024 }
    - type: kademlia
      enabled: true          # phase 2: false
      priority: 40
      config:
        config_version: 1
        network_id: "j178-rule7"
        mode: server
        routing_peer_policy: data-plane-trusted
        seed_sources: [peer-cache]
channels:
  desired: []
```

c1's, rendered by this host's script, the seed's address written as the placeholder and annotated the same way
(c2's differs only in `profile.name: j178-c2`, the listen port
47292, and its trust list naming c1 in place of c2):

```yaml
schema_version: 2
profile: { name: j178-c1 }
transport:
  backend: libp2p
  listen:
    addresses: ["/ip4/0.0.0.0/tcp/47291"]
  connectivity:
    required: true
    infrastructure: { allowed_peers: [] }
    autonat:
      version: 2
      client: { enabled: true, static_servers: [] }
      server: { enabled: true }
    relay:
      client: { enabled: true, static_relays: [] }
      server: { enabled: false }
    dcutr: { enabled: true }
identity: {}
trust:
  policy: static-allowlist
  allowed_peers: ["12D3KooWGc5ir2fEz8q75h8KDpkw5TFXv2uehrGU41xCpbfvkWtD", "12D3KooWPKUerMiEnMm1brdwQJBh3AieopLrJQW39Uo4NXr2oXUm"]
endpoints:
  registration_policy: configured-only
  entries: []
discovery:
  providers:
    - type: peer-cache
      enabled: true
      priority: 10
      config: { ttl: 7d, max_entries: 1024 }
    - type: static-bootstrap
      enabled: true
      priority: 20
      config:
        peers: ["/ip4/<SEED_PUBLIC_IPV4>/tcp/47199/p2p/12D3KooWGc5ir2fEz8q75h8KDpkw5TFXv2uehrGU41xCpbfvkWtD"]
    - type: kademlia
      enabled: true          # phase 2: false
      priority: 40
      config:
        config_version: 1
        network_id: "j178-rule7"
        mode: client
        routing_peer_policy: data-plane-trusted
        seed_sources: [peer-cache, static-bootstrap]
channels:
  desired: []
```

| PeerId | node |
|---|---|
| `12D3KooWGc5ir2fEz8q75h8KDpkw5TFXv2uehrGU41xCpbfvkWtD` | seed |
| `12D3KooWLD364Cvx3AyisPQousJQyEfA8KyHFXeJR8pPRL1np2uQ` | c1 |
| `12D3KooWPKUerMiEnMm1brdwQJBh3AieopLrJQW39Uo4NXr2oXUm` | c2 |

## Timeline (UTC)

| time | what |
|---|---|
| 17:25:28 | the seed starts, phase 1 (`enabled: true`); its log's one WARN: `libp2p_kad::behaviour: Failed to trigger bootstrap: No known peers.` (a seed with no seed of its own) |
| 17:26:16 | c1 and c2 start, phase 1, with empty peer caches |
| 17:26:31.8 / 17:26:32.3 | c1 / c2: `routing_peer_count` 1, the seed (`peers list`: the seed `connected`) |
| 18:19:22 | c1 and c2 restart into phase 2 (`enabled: false`) |
| 18:25:35 | the seed stops; 18:25:40 it restarts into phase 2. Both clients read the seed `connected: false` at 18:25:40 and `true` again at 18:25:55 |
| 18:29:32 | the clients stop |
| 18:35:42 | the seed stops; removed by the owner at about 18:48 |

## The reads

**Seed**, 280 reads, compacted by fabric-h2's operator: consecutive reads identical in `kademlia`, `connectivity`
(less `updated_at`) and `health` merged. There were two states, one per phase:

```text
status-enabled  17:25:28Z .. 18:25:20Z x240 {"kademlia":{"mode":"server","protocol_hash":"pytfx7hqbixqz5fqoeegiq3uaq","routing_peer_count":0,"nonempty_bucket_count":0,"active_queries_by_class":{"bootstrap":0,"targeted":0,"exploration":0},"pending_behaviour_dials":0},"connectivity":{"direct_inbound":"unknown","relay_inbound":"unavailable","active_relay_reservations":0,"target_relay_reservations":0,"active_relayed_peer_paths":0,"hole_punch_inflight":0,"preferred_path_policy":"direct_first"},"health":"healthy"}
status-disabled 18:25:40Z .. 18:35:27Z x40  {"connectivity":{"direct_inbound":"unknown","relay_inbound":"unavailable","active_relay_reservations":0,"target_relay_reservations":0,"active_relayed_peer_paths":0,"hole_punch_inflight":0,"preferred_path_policy":"direct_first"},"health":"healthy"}
```

Beyond those: `pre_auth.tracked_sources` went 0 to 1 at 17:26:28Z (phase 1) and at 18:25:55Z (phase 2) and stayed
1 with `pending_total` 0, the two clients sharing one egress address and so one source bucket; `ingress`'s two
tracked-peer counts were 0 throughout (no direct or broadcast traffic was sent).

**Clients**, 250 reads each (210 in phase 1, 40 in phase 2). Every change of the `kademlia` block's counts, the
`peers list` connection states, `direct_inbound` and `health`:

| client | read at | `routing_peer_count` / `nonempty_bucket_count` | queries in flight (bootstrap, targeted, exploration) / `pending_behaviour_dials` | seed / other client | `direct_inbound` | `health` |
|---|---|---|---|---|---|---|
| c1 | 17:26:16.3 | 0 / 0 | 0, 0, 0 / 0 | not connected / not connected | unknown | healthy |
| c1 | 17:26:31.8 to 18:19:02 | **1 / 1** | 0, 0, 0 / 0 | connected / never connected | unknown | healthy |
| c2 | 17:26:16.7 | 0 / 0 | 0, 0, 0 / 0 | connected / not connected | unknown | healthy |
| c2 | 17:26:32.3 to 18:19:02 | **1 / 1** | 0, 0, 0 / 0 | connected / never connected | unknown | healthy |
| c1 | 18:19:37 to 18:29:12 (phase 2, 39 reads) | **no `kademlia` member** | — | connected (but 18:25:40) / never connected | unknown | healthy |
| c2 | 18:19:22 to 18:29:12 (phase 2, 40 reads) | **no `kademlia` member** | — | connected (but 18:19:22 and 18:25:40) / never connected | unknown | healthy |

Queries did run: `last_query_progress_at` moved 21 times on c1 (17:26:18 to 18:15:01) and 22 times on c2
(17:26:17 to 18:17:14), 41 to 270 s apart. None was in flight at a 15 s read. c1's first phase-2 read found the
daemon holding its lock before its admin socket served, and is not a status read; the other 79 phase-2 reads
all parse, and none carries a `kademlia` member.

c1's last phase-1 read, whole:

```json
{
  "health": "healthy",
  "peer": "12D3KooWLD364Cvx3AyisPQousJQyEfA8KyHFXeJR8pPRL1np2uQ",
  "connectivity": {
    "direct_inbound": "unknown", "relay_inbound": "unavailable",
    "active_relay_reservations": 0, "target_relay_reservations": 0,
    "active_relayed_peer_paths": 0, "hole_punch_inflight": 0,
    "preferred_path_policy": "direct_first", "updated_at": 1798827542289
  },
  "ipc": {
    "data_connections": 0, "admin_connections": 1, "active_leases": 0,
    "cross_domain_capability_denied_total": 0, "peer_credential_refused_total": 0,
    "events_dropped_total": 0, "events_refused_total": 0, "events_dropped_at_close_total": 0
  },
  "pre_auth": { "tracked_sources": 0, "pending_total": 0 },
  "ingress": { "direct_tracked_peers": 0, "broadcast_tracked_peers": 0 },
  "kademlia": {
    "mode": "client", "protocol_hash": "pytfx7hqbixqz5fqoeegiq3uaq",
    "routing_peer_count": 1, "nonempty_bucket_count": 1,
    "active_queries_by_class": { "bootstrap": 0, "targeted": 0, "exploration": 0 },
    "pending_behaviour_dials": 0, "last_query_progress_at": 1798827301573
  }
}
```

## The four answers

**1. A client holding the other client as a routing peer through the seed: not reached, and not reachable with
this topology.** Each client held the seed as its one routing peer at most 15.6 s (c1) and 16.1 s (c2) after it
started: the first read showing it, an upper bound set by the 15 s cadence; when within that it was admitted was
not read. It held nothing more for 53 minutes while its
queries ran. The seed held no routing peer at all in 240 reads. The reason is the design, not the network: the
driver admits a peer to the routing table only on Identify evidence of this network's exact server protocol
(`try_admit` in `crates/transport/libp2p/src/runtime/kademlia_driver.rs`, `kademlia-integration.md` §7), a
client-mode node does not advertise that protocol (§5, "Client mode"), and "rust-libp2p never returns a
client-mode peer from a walk (SPIKE-003 F17)" (§7). `kademlia-integration.md` says so of the product as well:
"Client nodes are not assumed discoverable by PeerId through `FIND_NODE`". With one server and two clients, a
client can only ever learn the server. What would show discovery through a seed is a second **server-mode** node
that the clients do not name; behind this run's one NAT, that node's advertised addresses would be private ones
reachable only because both clients sit on the same host, so the run that proves it needs a second public host or
a node on another network. That is architect-cto's to draw; no substitute run was made.

Counts at the end of phase 1: seed 0 / 0, c1 1 / 1, c2 1 / 1 (`routing_peer_count` / `nonempty_bucket_count`).

**2. The seed's reachability class: neither, and its provider health is on no read surface.** `direct_inbound`
read `unknown` in all 280 of the seed's reads, never `not_verified` and never `verified_public`, and
`active_relay_reservations` read 0. Observed: no AutoNAT verdict was formed. No relay exists, so no reservation.

Why no verdict, inferred from the text and not observed (the seed's dials and probes were not read): a probe
server is eligible only if **this profile dialled it and holds that outbound connection**
(`architecture/transport/libp2p/AUTONAT.md` §3, Amendment 2026-09-09), and the seed could not dial either client,
both behind NAT with no inbound, so no eligible server existed. This is a finding of the topology, not of the run.
What verified public would take is not only more servers: `required_distinct_successes` of them (`integer[1..4]`,
2 by default, `architecture/config/config.schema.yaml`), each trusted, advertising the AutoNAT server protocol and
dialled by the seed (§3), and each dialling back only to a candidate whose IP equals the observed source of the
seed's probing connection (§7, "Dial-back target restriction"). Whether fabric-h2's outbound traffic leaves from its
forwarded public address was not measured, here or in ADR-0035's amendment of 2026-11-29, which names the same two
rules as what stood in the way at a single public node.

The provider's health itself was not read, because nothing carries it: the runtime keeps each provider's health
(`crates/transport/runtime/src/discovery.rs`, `HealthChanged`), and neither `admin.status` nor the daemon's log
shows it. `admin.status`'s `health`, `healthy` in every read, is the aggregate of the transport and of discovery,
discovery healthy when any of its providers is (`health_report` in `crates/transport/composition/src/runtime.rs`,
`aggregate_health` in `discovery.rs`), so it is not the Kademlia provider's. Inferred from the code, not observed:
the seed's provider was `Degraded` from its population alone, with no routing peer and no query that progressed
(its block never carried `last_query_progress_at`), by `RoutingView::health`
(`crates/api/kademlia-control-api/src/lib.rs`). The server-mode rule of `crates/discovery/kademlia/src/health.rs`,
`Degraded` without a strong class, downgrades only a population that is `Healthy`, so it did not decide the seed's
state: with a strong class the seed would have read `Degraded` all the same.

**3. `enabled: false` on the same hosts serves no block: observed.** The same entry with `enabled: false`, on the
same three nodes, gave 119 status reads (seed 40, c1 39, c2 40) with no `kademlia` member, where every parsed
phase-1 read on all three carried one.

**4. The limits of plan §22's notes of 2026-12-13 ("Limits carried by name"):**

- *`server_reachability_unverified` has no carrier:* not touched. The state it names, a server whose population
  is healthy degraded for want of a strong class, was never reached: the seed's population was not healthy
  (answer 2). Found beside it, wider than the limit as written: not only the reason but the provider's health has
  no read surface at all.
- *An active relay reservation with no advertised address counts as strong:* not touched; no relay.
- *The AutoNAT strong class held at unit level alone:* touched, not discharged. Over real hosts the class was not
  reached either. Why, in answer 2, is read from the text and not observed: an eligible server must be one the
  seed dials, which a single host does not show.
- *SPIKE-004's four deferred limits:* not touched; they bound what a strong class means, and none was held.

From the census in the same section, "real NAT, loss and latency behind a convergence figure": touched for the
client-to-seed path only (a real NAT and an Internet path, the seed in the routing table within one read); no
convergence between clients exists to be timed (answer 1).

## What this run does not show

- Two NATs meeting: both clients are one host behind one NAT.
- Anything over UDP or QUIC: the seed's forward is TCP only and every listener was TCP.
- The seed's own view of its connections: its `peers list` was not read. That the clients reached it is read on
  their side (`peers list` `connected`, the routing count) and on its side only as one pre-auth source.
- Reachability, delivery or retention on the data plane: no direct or broadcast message was sent.
- Restart with a warm cache: each phase started a fresh daemon, but only phase 1 started from an empty peer cache.

## Clean-up

fabric-h2: the owner ran the stop script at about 18:48Z; `~/j178` and the input directory of `fabric-probe-h2`
were removed, no process of that login and nothing on 47199 remained, and its home read as before the run (its
operator's read-back). The firewall was not changed. develop-qzapp: the two client profiles, their keys, the
archive and the reads were removed after this file was written.
