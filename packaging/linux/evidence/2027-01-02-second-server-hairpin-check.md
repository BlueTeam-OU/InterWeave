<!-- SPDX-License-Identifier: Apache-2.0 -->
# A second server-mode node on the seed's host: the hairpin check, 2027-01-02

The 2027-01-01 run (`2027-01-01-kademlia-between-real-hosts.md`) found that its clients could only ever learn the
seed, and that discovery through a seed needs a second **server-mode** node the clients do not name. On 2027-01-02
the owner decided that this second node would run on fabric-h2 beside the seed, reached on a second forwarded TCP
port (architect-cto's DECISION 01a2d592, job j186).

One rule of this build settled how that node could be reached. A node advertises its forwarded public address
only after AutoNAT has verified it: `address_advertisement.advertise_unverified_public_direct` is `literal[false]`
in `architecture/config/config.schema.yaml`, and no configuration can declare the address into Identify. Only
the seed could verify node2's address, and node2 reaches the seed's public address from inside the same host,
through the provider's NAT: a hairpin. architect-cto ruled (REPLY 01a2d596) that this hairpin was the go/no-go:
node2 must read `verified_public` within 10 minutes, or the run stops there and tries no other route to a verdict
on fabric-h2.

**Result: NO-GO.** No connection from node2 reached the seed, so the 60 + 10 minutes of the first run's shape
were not run. The clients were not part of this check.

The host's public address is written `<SEED_PUBLIC_IPV4>` throughout, as in the first run.

## The build and the hosts

The seed and node2 ran the first run's archive: `interweave-0.5.0-x86_64-unknown-linux-gnu.tar.gz` from the
release workflow's dry run 53118672376 of `main` at `2679f57ee2b000a969beab94096cbc6244c0db39`, sha256
`5a0e27544e2d5e2be2453ca2a8696d960b612dd83b3a57bd32080d65f5d4babb`. fabric-h2's operator checked that sha256 on
arrival; `transportctl --version` printed `0.5.0+2679f57ee2b0`.

| node | host | login | listens on |
|---|---|---|---|
| seed, Kademlia `mode: server`, AutoNAT server on | fabric-h2 | `fabric-probe-h2` | TCP 47199, forwarded 1:1 from the public address |
| node2, Kademlia `mode: server`, AutoNAT client | fabric-h2 | `fabric-probe-h2` | TCP 47198, in the same forwarded range |

Each node ran from its own XDG tree. Its throwaway key was minted on the host with `transportctl identity init`
by fabric-h2's operator, at 09:17Z, on the owner's word in that operator's session. Node2's port was picked by
fabric-h2's operator with devex-tooling. It lies in a range the provider forwards whole, with the source kept.
47198 itself had not been measured end to end, and no outside connect was made to 47198 or 47199 on this day.

| PeerId | node |
|---|---|
| `12D3KooWGu4LbGt9cbYHqU6Zqppj6F2ezEQtHcnT8JFXKgX3VctB` | seed |
| `12D3KooWN1AWBnFHEHWNbrmBCUhSkKigope3zFz1jscosEe5N1fB` | node2 |

## The profiles

Both files are shown as the run script wrote them. fabric-h2's operator ran that script verbatim (the file they
ran has sha256 `09e5abc87bb5adb68fb4c535562fa1fb716f5aa13cb3f16133b6e9f22e4709ae`) and holds a read-back of both
files, with the public address replaced. That read-back is not in the tree.

The go/no-go alone needs neither client, so the two trust lists name only each other. The clients' PeerIds would
have been added for the 60 + 10 minutes, with a fresh start of both nodes.

The seed's profile differs from the first run's (`2027-01-01-kademlia-between-real-hosts.md`, "The profiles") in
five places:

- `profile.name`: `j186-seed` in place of `j178-seed`.
- The Kademlia `network_id`: `"j186-second-seed"` in place of `"j178-rule7"`, so the two runs' nodes speak
  different Kademlia protocols.
- `autonat.server.enabled: true` in place of `false`.
- `infrastructure.allowed_peers` names node2 in place of being empty.
- The trust list names node2 in place of the two clients.

```yaml
schema_version: 2
profile: { name: j186-seed }
transport:
  backend: libp2p
  listen:
    addresses: ["/ip4/0.0.0.0/tcp/47199"]
  connectivity:
    required: true
    infrastructure: { allowed_peers: ["12D3KooWN1AWBnFHEHWNbrmBCUhSkKigope3zFz1jscosEe5N1fB"] }
    autonat:
      version: 2
      client: { enabled: true, static_servers: [], use_authorized_identify_servers: true }
      server: { enabled: true }
    relay:
      client: { enabled: true, static_relays: [] }
      server: { enabled: false }
    dcutr: { enabled: true }
identity: {}
trust:
  policy: static-allowlist
  allowed_peers: ["12D3KooWN1AWBnFHEHWNbrmBCUhSkKigope3zFz1jscosEe5N1fB"]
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
      enabled: true
      priority: 40
      config:
        config_version: 1
        network_id: "j186-second-seed"
        mode: server
        routing_peer_policy: data-plane-trusted
        seed_sources: [peer-cache]
channels:
  desired: []
```

Node2 names the seed only at the public address, both as its one AutoNAT server and as its one bootstrap peer. So
every connection it makes to the seed goes through the provider's NAT. `required_distinct_successes: 1` is a
run setting, below the default of 2, ruled by architect-cto for this check; it changes no default.

```yaml
schema_version: 2
profile: { name: j186-node2 }
transport:
  backend: libp2p
  listen:
    addresses: ["/ip4/0.0.0.0/tcp/47198"]
  connectivity:
    required: true
    infrastructure: { allowed_peers: ["12D3KooWGu4LbGt9cbYHqU6Zqppj6F2ezEQtHcnT8JFXKgX3VctB"] }
    autonat:
      version: 2
      client:
        enabled: true
        static_servers: ["/ip4/<SEED_PUBLIC_IPV4>/tcp/47199/p2p/12D3KooWGu4LbGt9cbYHqU6Zqppj6F2ezEQtHcnT8JFXKgX3VctB"]
        use_authorized_identify_servers: false
        required_distinct_successes: 1
      server: { enabled: false }
    relay:
      client: { enabled: true, static_relays: [] }
      server: { enabled: false }
    dcutr: { enabled: true }
identity: {}
trust:
  policy: static-allowlist
  allowed_peers: ["12D3KooWGu4LbGt9cbYHqU6Zqppj6F2ezEQtHcnT8JFXKgX3VctB"]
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
        peers: ["/ip4/<SEED_PUBLIC_IPV4>/tcp/47199/p2p/12D3KooWGu4LbGt9cbYHqU6Zqppj6F2ezEQtHcnT8JFXKgX3VctB"]
    - type: kademlia
      enabled: true
      priority: 40
      config:
        config_version: 1
        network_id: "j186-second-seed"
        mode: server
        routing_peer_policy: data-plane-trusted
        seed_sources: [peer-cache, static-bootstrap]
channels:
  desired: []
```

One script, run by fabric-h2's operator as `fabric-probe-h2`, wrote both files and did the rest. It started the
seed, then node2, and confirmed that both daemons answered `status` within 60 s. It then read both nodes'
`admin.status`, and node2's own addresses (`peers show`), every 15 s. It ended at the first read showing node2's
`connectivity.direct_inbound` as `verified_public`, or after 10 minutes, stopping both daemons either way.

## Timeline (UTC)

| time | what |
|---|---|
| 09:30:59 | the seed's log: `Failed to trigger bootstrap: No known peers` (a seed with no seed of its own, as in the first run) |
| 09:31:01 | the script's `phase enabled started` line, printed after it had launched the seed and, 2 s later, node2 (so the seed's line above comes first) |
| 09:31:06 | the seed's first read |
| 09:31:11 .. 09:40:54 | node2's log, 15 times, about every 40 s, as fabric-h2's operator quoted it (the peer replaced; not verbatim): `reconnect refused peer=<seed> class=PeerBackoff` |
| 09:41:08 | NO-GO: node2 not `verified_public` within 10 minutes; both daemons shut down (`stopped events_dropped=0 restart=false`) |

## What the reads show

- **The seed accepted nothing.** Its `pre_auth` block read `{"tracked_sources":0,"pending_total":0}` at the first
  read (09:31:06Z) and at the last (09:41:08Z). A tracked source leaves that table only by eviction when it is
  full (`crates/transport/runtime/src/preauth.rs`, `make_room_for_source`), so 0 at the last read means no source
  was ever admitted. The counter is live: in the first run the same counter went from 0 to 1 when the clients
  connected from outside. So on this day no TCP connection from node2 reached the seed's daemon at all, not even
  one later refused. Every read also shows no peers and `routing_peer_count` 0. (The seed's log is no evidence
  either way: it ran at the default level, and a connection is logged only at `debug`, `peer connected` in
  `crates/transport/composition/src/gate.rs`.)
- **node2 never had a connection to the seed.** Its last `admin.status` reads `direct_inbound: unknown`,
  `relay_inbound: unavailable`, Kademlia `routing_peer_count` 0, and `ingress.direct_tracked_peers` 0. At INFO
  its log records no dial outcome other than the backoff refusals; a failed dial is logged only at `debug`
  (`dial failed`, `crates/transport/composition/src/gate.rs`). The gate logs a reconnect refusal of one class
  once per streak (`ReconnectRefusals::changed` in the same file). A streak ends when a reconnect dial is admitted,
  when the peer connects, or when the peer leaves the trust list, and a refusal of another class starts a new one
  (`admitted` and `forget` in `gate.rs`; their callers in `crates/transport/composition/src/runtime.rs`). Here
  node2 never connected to the seed (the seed's counter above), its trust list did not change, and no other
  class was logged. So each of the 15 lines after the first follows an admitted redial: about 15 dials to the
  seed's public address were made, about 40 s apart, and none of them connected. The lines do not show why.
- **No address was observed.** Node2's own addresses stayed its private listener on 47198. No external
  address was added, and with no connection there was no Identify exchange to observe one. AutoNAT never had a
  candidate to probe, so the check failed before AutoNAT was reached. It is not a mismatch between the observed
  source and the candidate. architect-cto asked for the source address the seed observed: there was none.

## What this rules out, and what it does not show

**Ruled out:** the route architect-cto ruled. In its 10 minutes node2 made no connection to the seed through the
forwarded address, so it got no verdict: NO-GO, and under that ruling no other route to a verdict is tried on
fabric-h2.

**Inferred, not shown:** if the cause is a provider NAT that does not hairpin (below), a second server-mode node
on fabric-h2 can never get a verdict from a seed on the same host. It then never carries the forwarded address
in Identify, and so never reaches Kademlia peers on other hosts: `advertise_unverified_public_direct` is
`literal[false]` in `architecture/config/config.schema.yaml`. (A relay server's `declared_addresses` in the same
schema are a different channel, addresses handed to relay clients in reservations; they are not Identify's.) On
that inference, the second server-mode node of the discovery run needs a host with its own reachable address
on another network. That host is architect-cto's to put to the owner. Such a host would also remove two limits
this check would have carried: one host and one public address, and a one-observer verdict on a hairpin.

**Not shown:**

- **The cause.** No packets were captured on fabric-h2. A provider NAT that does not hairpin (does not loop a
  connection from inside back to the host's own public address) fits every read above, but is not shown by
  them. The forward worked from outside on 2027-01-01, when both clients reached the seed at 47199. On this day
  neither 47198 nor 47199 was connected to from outside, so a forward that stopped working since is not ruled out
  either.
- **Anything about the clients or about Kademlia discovery.** The clients took no part. Their binaries could not
  be fetched to develop-qzapp, because GitHub's artifact store dropped the connection from that host. A build of
  the same commit there was stopped before it compiled.
- **The 60 + 10 minutes.** The result made them moot on this host, so the question of extending the owner's
  window did not arise.

## Clean-up

Both daemons are stopped, and no `transport-daemon` is left under `fabric-probe-h2`. fabric-h2's firewall already
allowed TCP 47100-47199 before the run and was not changed. The range carries other services' ports too, so it
was not closed afterwards. At the time of writing, `~/j186` under `fabric-probe-h2` still holds both throwaway
keys, the archive and the script. Removing it was refused by the operator's session's own safety check, and
fabric-h2's operator passed it to the owner. On develop-qzapp the stopped build's worktree and directory were
removed.
