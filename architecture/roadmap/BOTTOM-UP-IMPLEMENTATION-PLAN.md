# Canonical bottom-up implementation plan

Status: **Accepted / normative implementation order** (ADR-0046)

This document defines the required construction order for the implementation workspace at repository root.

The numbered phase documents remain useful for **scope, product milestones, and release accounting**. They are not the dependency order in which production code should be activated. This document is the canonical dependency order.

The governing rule is:

> **A higher layer may not become functional until the contracts, invariants, fixtures, and conformance tests of the layers below it are green.**

A second mandatory rule is:

> **Root connection/dial admission must exist before any autonomous libp2p behaviour capable of originating dials (Kademlia, AutoNAT, Relay, or DCUtR) is enabled.**

A third rule is:

> **Run version-sensitive spikes immediately before the implementation boundary they unlock, then convert validated behavior into permanent regression/conformance tests.**

## 1. Dependency direction

```text
Frozen contracts / schemas / fixtures
              |
              v
       neutral API crates
              |
              v
  pure policies + state machines
              |
      +-------+--------+
      |                |
      v                v
 persistence       human domain
      |                |
      +-------+--------+
              |
              v
      minimal libp2p substrate
              |
              v
  root connection / dial policy
              |
      +-------+---------+
      |                 |
      v                 v
 direct + pubsub      discovery
      |                 |
      |              Kademlia
      |                 |
      +--------+--------+
               |
               v
 mandatory connectivity
 AutoNAT + Relay + DCUtR
               |
               v
       TransportRuntime
               |
       +-------+--------+
       |                |
       v                v
   daemon/IPC      embedded session
       |                |
   +---+---+            |
   |       |            |
 Claude  desktop      Android
               |
               v
   security / packaging / release
```

The root box is concrete, not aspirational. Prose contracts are paired with JSON Schemas under `architecture/contracts/schemas/` (ADR-0049) — the prose stays normative for **behaviour**, the schemas for **shape** — and frozen vectors under `fixtures/` are recomputed from their declared algorithms by `tools/checks/verify_fixture_vectors.py` on every CI run. Each schema's `x-contract.status` is `approved`: an authoritative implementation target, never a claim that anything implements it. **The flip to `active` is part of a stage's exit gate**, because "this stage is done" and "this contract now describes the wire" are the same claim; the flips are named per stage below.

## 2. Stage 0 — implementation foundation

### Objective

Turn the repository skeleton into a reproducible Rust/test workspace without implementing product behavior.

### Activate

```text
Cargo.toml
Cargo.lock
rust-toolchain.toml
xtask/
tests/support/
fixtures/
```

The root workspace starts with only the packages needed by this stage. Do not activate all planned members at once.

### Already in place — do not rebuild

`tools/checks/` carries the tree checks — ADR index/template conformance, semantic collisions, licence headers, contract validation, fixture recomputation, documentation integrity, and guard wiring — each with a self-test beside it, and `.github/workflows/ci.yml` runs all of them. Three fixture sets are materialized and recomputing (table below). Stage-0 work builds on this rather than duplicating it.

### Landed

- the toolchain is pinned in `rust-toolchain.toml`, and edition, MSRV, inherited lints, shared dependency versions and the release profile are declared once in the root `Cargo.toml`;
- `xtask` is the workspace's first member. `cargo xtask checks` runs the tree checks, `cargo xtask ci` adds fmt, clippy, tests and every self-test. It **calls** the `tools/checks` scripts rather than reimplementing them, and a unit test reads that directory from disk so a guard added later cannot be missing from the local run;
- `tests/support` (`interweave-test-support`) is the test-only harness, with a fixture loader and strict lower-case hex. Its suite proves the frozen vectors load from Rust with no product networking — the question `verify_fixture_vectors.py` cannot answer, since that script owns whether they are *correct*;
- `tools/checks/check_docs_integrity.py` is a real guard: relative links, heading anchors, and every YAML file and `yaml` block;
- CI reports a third context, `rust` (fmt, clippy, workspace tests).

### Work remaining

Nothing. Every exit-gate item below is met; the stage closes when its final change lands.

### Required fixtures

All materialized, and recomputed on every CI run by `tools/checks/verify_fixture_vectors.py` — 100 vectors. Each declares its algorithm, is recomputed from the specification rather than from the fixture, and is anchored to its ADRs. ADR-0047 InterWeave identifiers were the inputs throughout; no former working-namespace alias is materialized anywhere.

| Fixture | Derivation source | File |
|---|---|---|
| DirectContentFingerprintV1 | `contracts/ENDPOINTS.md`; golden in ADR-0047 | `fixtures/direct-v3/direct-content-fingerprint-v1.json` |
| DirectMessageV2 request framing (byte order pinned big-endian in `transport/libp2p/DIRECT.md`) | `transport/libp2p/DIRECT.md` §Request | `fixtures/direct-v3/direct-message-v2-frame.json` |
| BIP-39 entropy/checksum mnemonic + Ed25519 secret -> public key -> PeerId | `contracts/IDENTITY-RECOVERY.md` | `fixtures/identity/ed25519-bip39-entropy-v1.json` |
| GossipSubMessageIdV1 | `transport/libp2p/PUBSUB.md`; golden re-frozen by ADR-0047 | `fixtures/gossipsub/gossipsub-message-id-v1.json` |
| GossipSub topic key | `transport/libp2p/PUBSUB.md` topic mapping; golden in ADR-0047 | `fixtures/gossipsub/gossipsub-topic-key-v1.json` |
| Kademlia network hash / protocol namespace | `docs/architecture/kademlia-integration.md`; golden in ADR-0047 | `fixtures/kademlia/kad-network-namespace-v1.json` |
| IPC maximum payload/frame (payload-fit invariant; major 3 from the Stage 22 release, ADR-0067 decision 7) | `contracts/LOCAL-IPC.md` §Framing | `fixtures/ipc-v3/ipc-v3-payload-fit.json` |
| EndpointId derivation and grammar vectors (ADR-0067: the id is derived from the endpoint's key, and the file's `verdict-*` vectors are the derived grammar's) | `contracts/ENDPOINTS.md` + `contracts/schemas/endpoints/` | `fixtures/endpoints/endpoint-id-derivation-v2.json` |
| Endpoint directory v1 framing (byte order pinned big-endian in `transport/libp2p/ENDPOINTS.md`) | `transport/libp2p/ENDPOINTS.md` §Endpoint directory protocol | `fixtures/endpoints/endpoint-directory-v1-frame.json` |
| HumanChatV2 envelope vectors | `clients/human/HUMAN-CHAT.md` + `contracts/schemas/human-chat/` | `fixtures/human-chat-v2/human-chat-v2-envelope.json` |
| configuration-v2 vectors | `architecture/config/config.schema.yaml` + examples | `fixtures/config/config-v2-cross-field.json` |

Distinctness is a per-algorithm property. Derivation vectors must not collide — two edge cases sharing a digest means they stopped distinguishing anything. Verdict sets (`endpoint-id-derivation-v2`, checked as one set with the derivations it holds beside its verdicts, `human-chat-v2-envelope`, `config-v2-cross-field`) repeat `true` and `false` by design, so the collision rule is off for them.

### Exit gate

- reproducible toolchain;
- every fixture in the outstanding table above is materialized and recomputing in CI;
- fixture tests execute without product networking;
- architecture integrity checks run through `xtask`/CI;
- no product crate above this stage is active.

## 3. Spike execution policy

Spikes are **just-in-time implementation gates**, not a large front-loaded phase.

| Spike | Run before | Decision/evidence that must be converted into permanent tests |
|---|---|---|
| SPIKE-002 | Stage 6 direct v2 | **CLOSED 2026-08-24, PASS** — rust-libp2p request/response scheduling, concurrent same-key retries, negotiation/failure behavior |
| SPIKE-003 | Stage 10 Kademlia | **CLOSED 2026-08-30, PASS for the stage; v1 release gate still open** — driver behavior, autonomous dials, client/server mode, private namespace, routing/query behavior |
| SPIKE-004 | Stage 11 mandatory connectivity | **PHASE A CLOSED 2026-09-01, PASS for implementation; the exit gate's NAT row was ruled satisfied by the containerised matrix on 2026-09-09 with three deferrals; PHASE B CLOSED by the record of 2026-09-26, effective on its landing — four items PASS / MEASURED at 6500391e, the interface-change row MET at #129's final code (36fd72a2), four limits deferred by the owner and carried as named limits (SPIKES.md's closing record); STAGE 11 CLOSED 2026-09-27 on that evidence with the four limits carried (§14's closing record)** — AutoNAT v2, Relay v2, DCUtR, infrastructure class, dial admission, deployment/NAT matrix |
| SPIKE-010 | Stage 11 `mdns` deadline, before Stage 12 composes the provider | a multicast domain that carries and one that blocks, each measured before a node runs; two nodes discovering each other with the address book untouched (guarantee 13); degraded-not-fatal on a host-blocked node, silent-not-degraded on the blocking domain. **CLOSED 2026-09-27, PASS** — six rows at af489d38 (`spikes/spike-010/REPRODUCTION-2026-09-27.log`): carrying and blocking domains measured, discovery attributed to `mdns` with both address-book doors shut, path-blocked silent and not degraded, host-blocked degraded with static healthy, a crafted relayed announcement refused, rediscovery after interface change; limits IPv6, a real LAN, real hardware, a real path element, the flood row's per-record time; the promotion into `tests/discovery-conformance`'s multicast tests owed (p2p-network-dev) |
| SPIKE-006 | identity recovery implementation in Stage 3 | **CLOSED 2026-08-19, PASS** — exact 32-byte Ed25519 secret import/export and same-PeerId restore |
| SPIKE-001 | Stage 16 Claude bridge | **CLOSED 2026-10-03, PASS for implementation against Claude Code 2.1.285** — the handshake era, the development-flag delivery condition, the `plugin.json` `channels` manifest, the tag rendering and escaping, deferred tools, SIGINT shutdown; four architecture sentences amended on the verdict (SPIKES.md's record); eight things not established, carried into §19 |
| SPIKE-005 | admin hardening when enabled | stronger same-user local admin boundary |
| SPIKE-007 | optional encrypted key-at-rest feature | selected audited envelope/KDF/AEAD behavior |
| SPIKE-011 | the §29 store work, and any §22 release that ships a human store | **CLOSED 2026-10-21, PASS for the first candidate** (SPIKES.md's Result; the index rows schema v8) — was: the page-cipher store build for Linux and Android, its open/commit/read cost against the plaintext baseline the spike itself defines (none exists today) under ADR-0060 decision 4's criterion, RETENTION.md's deletion property on the encrypted file, the licence and vendored-advisory consequences; its Result pins the mechanism within ADR-0060 decision 4 or records the fallback |
| SPIKE-012 | withdrawn 2026-10-21 | opened by ADR-0061's first draft to measure two embedded runtimes in one Android service; withdrawn the same day when a user identity became an EndpointId of the node (one runtime, one lease per identity); the number is kept, `SPIKES.md` says why |
| SPIKE-008 | Stage 17 Android lifecycle/packaging | foreground service, secure recovery UI, backup/D2D behavior, store policy |
| SPIKE-009 | Stage 17 Android key custody | Android Keystore wrapping/invalidation and exact-PeerId preservation |

A spike directory is evidence gathering. Production code must not depend on a spike package.

## 4. Stage 1 — neutral contracts and configuration

### Objective

Implement the stable types and validation boundaries that every higher layer consumes.

### Activate

```text
crates/api/transport-api          # ACTIVE
crates/api/discovery-api          # ACTIVE
crates/api/trust-api              # ACTIVE
crates/api/local-client-api      # ACTIVE
crates/api/ipc-protocol           # ACTIVE
crates/api/kademlia-control-api   # ACTIVE
crates/config/profile-config      # ACTIVE
```

`transport-api` is a workspace member: identifiers, payloads, capabilities, status, and the error vocabulary, with `tests/schema_agreement.rs` holding them to the frozen schemas. `trust-api` follows it: deny-by-default `PeerTrustPolicy`, endpoint narrowing that cannot widen, and the ADR-0036 infrastructure set as a separate type. `discovery-api` completes the trio: candidates, provider descriptors, and the provider event stream, with no dependency on `trust-api` so a provider cannot reach a trust decision at all. `local-client-api` adds the session boundary: `admin.*` is not representable in a data session's capability set, and source endpoint is derived from the lease with no API accepting one. `ipc-protocol` adds the frame codec and handshake: the decoder refuses an over-ceiling declared length before allocating, and the authority domain comes from the accepting socket rather than the frame. `kademlia-control-api` adds the driver port, whose missing record and dial commands are the substance of peer-routing-only. `profile-config` completes the set: all five endpoint cross-field rules, tested against the sixteen frozen vectors in `fixtures/config/` rather than against a reading of the schema. All seven Stage 1 crates are now active; what remains for the exit gate is the `tests/transport-contract` suite.

### Hard dependency rule

These neutral contract crates must not depend on:

```text
libp2p
Slint
Android/JNI
SQLite
Claude/MCP implementation libraries
platform-specific socket/process types
```

### Implement

- PeerId representation boundary;
- EndpointId, ChannelId, MessageId and DirectDestination;
- payload/media-type models;
- transport capabilities/status/events/errors;
- ConnectivitySummary and path-neutral status types;
- discovery candidate/event/health/hint contracts;
- trust decisions and policy inputs;
- LocalDataSession / LocalAdminPort interfaces and models;
- IPC v2 request/event/error models;
- configuration-v2 structures and cross-field validation;
- Kademlia neutral control commands/results/snapshots.

### Tests

- pure unit tests beside types/validators;
- public API consumer tests where useful;
- frozen fixtures under root `fixtures/`;
- initial `tests/transport-contract` cases that do not require a backend.

### Exit gate

- all frozen limits and grammars match the architecture — checked mechanically, not by reading: serde types round-trip against the JSON Schemas under `architecture/contracts/schemas/` (an instance serialized from a Rust type validates against its schema, and every schema-valid instance deserializes), exercised in `tests/transport-contract` with a real JSON Schema validator. Note that instance conformance and definition agreement are different checks and both are needed: each crate's own suite compares enum members and bounds against the schema text, while `tests/transport-contract` validates actual serialized values;
- all config cross-field rules pass/fail exactly as specified;
- neutral crates remain free of backend/UI/platform dependencies;
- no real Swarm/networking exists yet.

Stage 1 flips **no** `x-contract.status`: types that compile are still an implementation target, not wire behaviour. The first flips come with the stages that put shapes on a wire or into a store.

## 5. Stage 2 — pure policies and state machines

### Objective

Implement security/routing/retention logic that can be exhaustively tested without sockets or libp2p.

### Activate

```text
crates/transport/runtime           # ACTIVE — pure modules first
crates/human/chat-protocol         # ACTIVE
crates/human/core                  # ACTIVE
```

`crates/transport/runtime` is a workspace member carrying its pure modules only: `endpoint_registry` first — leases, generations, deterministic default resolution, and the local/coarse failure split. The connection-policy and human-domain modules follow, each with its tests in the same change.

Backend-specific policy modules may be created under `crates/transport/libp2p` only if they remain pure and do not start a Swarm.

### Implement transport/runtime state

- EndpointRegistry state machine;
- exclusive EndpointId leases and lease generations;
- local subscription registry;
- endpoint policy intersection;
- deterministic default endpoint resolution;
- direct admission decisions;
- reply-token lifecycle;
- dedup key and positive-record semantics;
- in-flight reservation state;
- bounded direct ingress token-bucket state;
- resource accounting.

### Implement connection-policy state

- DialAdmissionGate decision logic;
- connection classes;
- per-address success/failure state;
- known-good address preference;
- address quarantine;
- peer-wide versus address-scoped backoff;
- pre-auth accounting decisions.

### Implement human domain state

- HumanChatV2 parsing/validation — envelope, markdown subset, bounded decompression (ADR-0050) — with conformance cases landing in `tests/human-chat`;
- message presentation state;
- pending/retrying/transport-terminal outbound state;
- unread/read/kept inbound state;
- Keep action as local-only post-read state transition;
- no remote input capable of selecting local retention.

### Mandatory retention transitions

```text
outbound pending
  -> transport terminal acceptance/publication
  -> remove durable pending copy

incoming
  -> unread
  -> durable

unread
  -> read + not kept
  -> remove durable copy

unread/read
  -> read + receiver Keep
  -> durable kept
```

### Exit gate

All state machines are deterministic and covered without real networking. In particular:

- endpoint ACL can only narrow trust;
- remote source endpoint cannot claim identity/authority;
- same message ID with different body is a conflict;
- default-endpoint changes do not reroute an already accepted retry key;
- remote content cannot set `Keep`;
- admin/data authority intersection cannot be widened by client-kind claims.

## 6. Stage 3 — persistence and identity/config storage

### Objective

Make durable state correct before network events can depend on it.

### Activate

```text
crates/human/store                 # ACTIVE
crates/discovery/cache             # ACTIVE
crates/config/profile-config       # ACTIVE — persistence/storage portions
```

`tests/human-retention` is a workspace member alongside them, carrying the `RETENTION.md` §9 conformance cases. Case 13 — Android system backup excludes the human store — is an `allowBackup` packaging property and stays open until Stage 17; the suite names it as uncovered rather than leaving its absence to be discovered.

Identity storage may be implemented in the lowest appropriate runtime/identity crate after SPIKE-006 validates the portability boundary. **SPIKE-006 passed** ([`spikes/spike-006/`](../../spikes/spike-006/README.md)) and `crates/identity/profile-identity` is that crate — the lowest one permitted to know about libp2p, translating to `TransportIdentity` at its own boundary so the PeerId type stops there. The derivation itself is already pinned: `fixtures/identity/ed25519-bip39-entropy-v1.json` recomputes entropy -> word indexes -> Ed25519 public key -> PeerId against the contract's golden on every CI run, so SPIKE-006's open question is narrowed to the libp2p API boundary — extracting and re-importing the exact 32-byte seed without transformation.

### Human store

Use purpose-specific durable tables/state such as:

```text
pending_outbound
unread_inbound
kept_inbound
contacts
preferences
```

Do **not** introduce a generic durable `messages` or `conversation_history` table.

### Discovery/peer cache

Implement bounded advisory persistence for:

- PeerId/address observations;
- TTLs and timestamps;
- successful-address observations;
- protocol capability observations;
- optional negative capability observations.

The cache is safe to delete and never contains trust authority or application messages.

### Identity/config persistence

Implement:

- profile path/state separation; **landed**;
- atomic config/state writes; **landed**;
- owner-only key storage for standard v1; **landed**, and `load` refuses a key whose mode has been widened rather than repairing it;
- exact Ed25519 identity persistence; **landed** in `crates/identity/profile-identity`, after SPIKE-006 established the seed boundary;
- optional mnemonic backup/verify/restore; **landed** — SPIKE-006 passed, and `verify` is a read-only path that touches no file;
- no mnemonic/private-key material in logs/IPC/network; **landed** structurally — `RecoveryPhrase` has no `Display` and no `Serialize`, and both it and `RecoveryRecord` redact their `Debug`.

### Tests

`tests/human-retention` must exercise real durable-store reopen/crash behavior:

```text
pending outbound survives restart
unread inbound survives restart
read-unkept is absent after transition/restart
receiver-kept survives restart
transport-terminal outbound is deleted
storage failure prevents accepting new human delivery
```

### Exit gate

Persistence invariants survive process restart and failure injection before any networking is allowed to rely on them.

With the mnemonic backup/verify/restore path implemented, flip `contracts/schemas/identity` from `approved` to `active` (ADR-0049) — the record shape stops being a target and starts describing real backup files. **Done**: `RecoveryRecord` produces and consumes that shape, and it is a boundary in the negative-conformance suite, so the claim is checked rather than asserted.

## 7. Stage 4 — minimal libp2p substrate

### Objective

Create the authenticated transport substrate only.

### Activate

```text
crates/transport/libp2p            # ACTIVE
```

### Implement first

```text
Swarm task ownership
Ed25519 PeerId
TCP
Noise
Yamux
Identify
bounded internal command/event channels
deterministic shutdown
```

Stage 4 does not enable GossipSub, direct v2, Kademlia, AutoNAT, Relay or DCUtR.

At Stage 4 they were **absent from the `libp2p` feature list** rather than merely unused, so none could be switched on by a `use` statement or a stray builder call. A behaviour that is not compiled cannot be enabled by accident, which is the cheapest way to keep §3's promise that admission policy is never retrofitted.

Each later stage added its own and only its own: `request-response` at Stage 6, `gossipsub` at Stage 7, `kad` at Stage 10, and `autonat`/`relay`/`dcutr` at Stage 11. **That list is now empty of behaviours this stage builds, so from Stage 11 on the promise is kept by the gate and its tests rather than by the compiler** (`mdns` and `dns` joined the list on 2026-09-20 under this stage's own section, which owns both — the mDNS mechanism gated off, its deadline MET by SPIKE-010's run of 2026-09-27, composition gating it from here; the DNS transport built) — which is the reason Stage 11 spends two whole steps on attribution and on SPIKE-004's D1/D2/D3 before it touches the manifest.

The dial path runs through the Stage 2 `ConnectionPolicy` from the first line of substrate code. Stage 5 owns making that gate **root** — behaviour-originated dials, the ConnectionManager, the retry scheduler, and feeding connection outcomes back into the policy so backoff has something to act on. What Stage 4 declines to do is ship a dial path with no gate and add one later.

### Exit gate

Two local test peers can:

- listen/dial through a temporary minimal harness;
- authenticate the expected PeerIds with Noise;
- exchange Identify state;
- shut down without leaked tasks;
- preserve identity across restart.

**Met.** `crates/transport/libp2p/tests/two_peers.rs` runs all five clauses over loopback TCP rather than a mock, and `shutdown` awaits the task's join handle — "without leaked tasks" is only checkable if something waited for the task to end.

## 8. Stage 5 — root connection and dial admission

### Objective

Create the mandatory security/control funnel before autonomous network behaviours are activated.

### Implement

```text
ConnectionManager
DialAdmissionGate
address book
known-good address selection
per-address quarantine/backoff
peer-scoped punitive backoff where justified
connection limits
pre-Noise pending-handshake limits
handshake timeout
per-source/pre-auth rate accounting
connection class reconciliation
```

Every future dial origin must be representable and observable:

```text
manual/direct
discovery reconnect
kademlia-query
autonat
relay
dcutr
```

### Required poisoning test

For a trusted PeerId with both a known-good address and an attacker-supplied wrong-key address, the wrong address must be quarantined without suppressing the known-good route through peer-wide punitive backoff.

### Exit gate

- root admission is the only policy authority for outbound Swarm dials;
- denied autonomous-behaviour dial attempts cannot reset backoff;
- pre-Noise work is bounded;
- address poisoning cannot peer-wide suppress a healthy trusted route.

No Kademlia/AutoNAT/Relay/DCUtR is enabled before this gate passes.

**Met.** `tests/connectivity/tests/stage5_dial_admission.rs` proves all
four over loopback TCP, and the structural half is in the type system
rather than in a convention:

- **Root admission.** The raw `Swarm` is private to `GatedSwarm`, whose
  `dial` takes an `AdmittedDial` that can only be *derived* from a
  `DialTicket` — so a call site that forgets to ask does not misbehave,
  it does not compile. The behaviour path is closed too:
  `OutboundAdmission` refuses any dial whose connection id the root
  admission did not just ticket, which is the hook Kademlia, AutoNAT,
  Relay and DCUtR will each go through.
- **Denied autonomous dials.** A refusal produces no ticket, and every
  path that records an outcome requires one. Proved for each autonomous
  origin in turn.
- **Pre-Noise work.** `PreAuthAdmission` answers
  `handle_pending_inbound_connection`, which runs *before* the upgrade
  and whose `Err` aborts it; the handshake timeout comes from the same
  limits, so the accounting and the transport agree about when a
  handshake is over.
- **Address poisoning.** A wrong-key address is quarantined and the
  expected peer's own backoff is untouched, so the route that was
  working stays dialable. Both halves are mutation-checked.

Every claim above was verified by breaking the code and watching the
test fail, which is the only evidence that distinguishes a test of the
behaviour from a test written from the same belief as the code.

Stage 6 did not open on this alone: its prerequisite was SPIKE-002.
That spike was run and closed **PASS** on 2026-08-23 — see
[`spikes/spike-002/`](../../spikes/spike-002/README.md) — and Stage 6
was opened on 2026-08-25, once that record had merged, by moving
`workspace.metadata.interweave.status` to `stage-6-direct-v2`.

## 9. Stage 6 — direct protocol v2

### Prerequisite

Run and close **SPIKE-002** first. **Closed 2026-08-23: PASS** —
[`spikes/spike-002/`](../../spikes/spike-002/README.md). It cleared the
withheld-`AcceptedV2` pattern, the bounded reservation map under real
request-response scheduling, and the GossipSub authenticity-before-cache
ordering, and it left four findings this stage inherits:

1. timeout attribution is a race — a responder that times out first
   leaves the requester reading `Io`, not `OutboundFailure::Timeout`;
2. a `ResponseChannel` held across an await may no longer be answerable
   when the answer is ready, and producing a response is not evidence
   the peer heard it;
3. `OutboundFailure::UnsupportedProtocols` is the major-version signal;
4. one connection serves both protocol families.

### Implement

```text
/interweave/direct/2.0.0
DirectMessageV2 codec
AcceptedV2 / rejected status mapping
source/destination EndpointId handling
media_type absence encoding
48 KiB payload limit
DirectContentFingerprintV1
in-flight reservations
direct dedup
per-trusted-peer/global ingress rate limits
```

Initially route to an in-process EndpointRegistry/LocalDataSession implementation; desktop IPC is not required yet.

The codec is built against frozen bytes, not re-derived: multi-byte integers are big-endian — pinned in `transport/libp2p/DIRECT.md`, a gap the fixtures forced — and `fixtures/direct-v2/direct-message-v2-frame.json` carries the six framing vectors, including default-destination (`destination_endpoint_len = 0`), absent media, empty payload, and both endpoints at the 64-byte ceiling.

### Required real-network tests

Under `tests/direct-v2` and `tests/endpoint-routing`:

- explicit destination endpoint;
- omitted destination -> configured default;
- offline/unknown/policy-denied -> coarse `no_route`;
- Accepted only after exact endpoint queue admission;
- concurrent same-key retransmission -> one enqueue (proven in process;
  the WIRE test is owed from the stage whose admission yields — see
  below);
- same ID/different body -> conflict;
- retry after default endpoint change returns original accepted route;
- 48 KiB payload boundary;
- direct ingress rate limiting.

### Exit gate

Direct v2 is correct end-to-end between real Rust peers before IPC or UI integration exists.

Flip to `active` (ADR-0049): `contracts/schemas/direct`, and the
direct-routing shapes of `contracts/schemas/endpoints` —
`direct-destination` and `endpoint-id`. From `contracts/schemas/common`,
`message-id` and `peer-id` only.

`endpoints/message-received` stays `approved`. It describes a JSON IPC
event with a required `mode` field; the in-process `DirectEvent` this
stage delivers has no such field and is not serialized at all, and the
direct wire carries the frozen binary frames instead. Marking it `active`
would tell a consumer that an unimplemented Stage 13 shape is current
behaviour.

`common/channel-id` stays `approved`, and Stage 7 closing did **not**
change that. ADR-0049 defines `active` as describing the **current
wire**, and no wire carries a ChannelId string. Stage 7 derives a topic
from one — `sha256("interweave/topic/v1\0" ‖ channel)`, transmitted as
the hex of that hash — and the `BroadcastMessageV1` envelope carries no
ChannelId at all, deliberately, so that a publisher cannot assert a
channel that disagrees with the topic it published on. Join, Leave and
Publish are in-process commands, not wire documents.

Flipping it would tell a consumer enumerating active schemas that raw
ChannelId strings are an implemented interoperable shape. They are not:
what crosses the wire is a hash, and the string exists only either side
of it. This is the same reasoning that keeps `endpoints/message-received`
approved above, for the same reason — the difference between a shape the
project intends and a shape something transmits.

The original wording named the whole of `common`, which was the mistake
worth recording: a family-wide flip would have carried schemas whose wire
does not exist.

`endpoints/endpoint-config` stays `approved`: the config shape is not a
wire at all. (`endpoints/directory-response` was `approved` here at Stage
6 because the directory exchange was still Stage 8 work; Stage 8
implemented `/interweave/endpoints/1.0.0` and flipped it to `active`.)

**Met.** Every clause of the implement list is exercised over loopback
TCP between two real peers, and the frozen framing is byte-compared
rather than re-derived.

- **Routing.** `an_explicit_destination_reaches_exactly_that_endpoint`
  and `an_omitted_destination_reaches_the_configured_default` cover the
  two selectors; `stage6_model_b_over_the_wire.rs` proves ADR-0030
  Model B as an invariant — each endpoint receives only what was
  addressed to it, and an endpoint name this stage never heard of routes
  like any other.
- **Coarse refusal.** `an_unknown_endpoint_is_indistinguishable_no_route`,
  `a_destination_endpoints_inbound_policy_is_coarse_no_route` and
  `every_resolve_failure_is_no_route_on_the_wire` hold unknown, disabled,
  unleased, missing-default and policy-denied to one wire code.
- **The acceptance point.**
  `a_full_endpoint_queue_is_overloaded_and_never_falsely_accepted` proves
  `AcceptedV2` follows queue admission rather than preceding it.
- **Dedup and retry.** `the_same_id_with_a_different_body_is_refused`
  and `a_matching_retry_replays_the_stored_route_after_the_default_moves`
  cover conflict and cached-route replay.
- **Payload boundary.** `a_payload_at_the_ceiling_survives_the_wire`,
  `an_over_ceiling_payload_is_answered_too_large` and
  `a_declared_payload_past_the_ceiling_is_too_large` cover 48 KiB from
  both sides, including a declared length that never arrives.
- **Ingress limits.** `stage6_ingress_rate_limits.rs` proves the per-peer
  burst is spent, that inventing source endpoints mints no allowance, and
  that a flooding peer does not spend a quiet peer's. The GLOBAL bucket
  needed its own case: the other three spend 64 and 96 against a burst of
  256, so a regression disabling the shared bucket would have passed all
  of them. `the_global_bucket_bounds_peers_that_are_each_within_their_own`
  puts sixteen peers at exactly their own allowance, so no per-peer bucket
  refuses anything and the 512 attempts are still cut down.

Verified by breaking the code and watching the specific test fail, not by
reading the tests and agreeing with them.

**The concurrent same-key retransmission clause is met by SCOPE, not by a
wire test**, and the distinction is recorded rather than glossed: the
ADR-0019 amendment of 2026-08-27 binds waiter retention from the first
stage whose admission yields while holding a reservation, and this
stage's admission does not yield. See below for what that leaves
unimplemented and what it does not excuse. Every other clause of the
implement list and the required-test list is proven above.

#### Met by scope: the concurrent-retransmission clause

Two separate things are true here, and an earlier draft of this section
conflated them into a claim of proof that does not exist.

**1. The runtime does not retain a waiter's channel, and is not yet required to.**
`handle_direct` passes `AttachedAsWaiter` straight to `waiter_response`,
which reads the dedup cache: a record means the owner already finished
and the waiter is answered with the stored route, and, **as this gap was found**, no record meant
the waiter was answered `overloaded` — a waiter attaching while the owner
was still in flight was refused rather than held. The reply is corrected
(the helper returns `None` and the caller asserts the branch is
unreachable); what remains unimplemented is the retention itself.

`contracts/ENDPOINTS.md` still requires that "an attached waiter holds a
response channel until the owner's admission resolves", and
`transport/libp2p/DIRECT.md` still says matching concurrent duplicates
"attach as waiters and receive the same eventual response". Both
sentences now carry the amendment's scoping beside them: the retention
binds from the stage whose admission yields, and a synchronous admission
may treat the branch as unreachable provided it does not answer it as
exhaustion.

So this is no longer a contract-to-code gap. It is a requirement with a
stated start, and this stage is before it — which is why the clause
above reads met by scope rather than met by proof. An earlier draft of
this section called it a gap, and that was accurate until the amendment
landed.

**2. Nothing tests it, and the in-process test does not.**
`a_concurrent_matching_copy_attaches_instead_of_enqueuing` asserts that
`admit_structured` returns `AttachedAsWaiter` and that nothing was
enqueued. It never calls `waiter_response`, so it cannot observe the
refusal above. Citing it as proof of the clause was wrong.

**Why no wire test exists either.** `handle_direct` is synchronous and
`admit_structured` acquires, resolves, enqueues and releases inside one
call without yielding, so two admissions cannot overlap and a second
arrival is always a dedup cache hit. SPIKE-002/A11 reached the waiter
path only because its harness parks the owner's `ResponseChannel` and
defers admission by a synthetic 600 ms — it models an admission that
yields — which Stage 13's IPC boundary does not make it (ADR-0019, A 2026-09-28).

So the path is unreachable today AND unimplemented. Before the amendment
the second fact was the one that blocked this gate — an unreachable path
that is wrong is still wrong. The amendment changed which of the two
matters: the retention is not owed until admission yields, so leaving it
unimplemented here is no longer a gate failure.

What the amendment does NOT excuse is answering the branch wrongly, and
that half was fixed rather than scoped away — `waiter_response` returns
`None` and the caller asserts unreachability instead of replying
`overloaded`. The wire test becomes owed the moment admission yields.

**One thing this does NOT license.** The reservation map's waiter
accounting must not be removed as dead weight — A11 measured the
unbounded version as a memory-exhaustion vector, 40 copies attaching 39
waiters with zero refusals, and charging waiters against the same budgets
as owners is the fix. The bound is correct; what is missing is the
channel retention above it.

**Settled by the ADR-0019 amendment of 2026-08-27**, which scopes when the
rule binds rather than weakening it: waiter retention takes effect at the
first stage whose admission yields while holding a reservation — not
the local-client IPC boundary, as this note first predicted (ADR-0019,
A 2026-09-28) — and until then the branch may be treated as
unreachable. The bound on waiters is untouched and mandatory in every
stage.

Retention was not implemented now on purpose. It would be a parking
mechanism for a path that cannot execute for several stages,
unexercisable end to end, and that is the shape — implemented,
unit-tested, called by nothing — that produced two P1s on PR #38 and
motivated `tools/checks/check_domain_fns_are_called.sh`.

**The code now says so rather than answering.** `waiter_response` returns
`Option`, so a missing owner outcome is an absence the caller must handle
instead of a refusal the function invents, and `handle_direct` asserts
the branch is unreachable rather than replying `overloaded`. If admission
ever yields without the retention being built, that assertion fires in
test builds; in release the exchange is left for the peer's retry, which
a settled owner then answers from cache — recoverable, where a wrong
answer would be final.

## 10. Stage 7 — GossipSub broadcast

### Implement

- signed GossipSub;
- strict validation;
- frozen `GossipSubMessageIdV1` based on signed source PeerId + GossipSub wire sequence;
- ChannelId -> topic derivation;
- ADR-0029 `Accept` / `Ignore` / `Reject` mapping;
- join/leave and local subscription state;
- resource/backpressure limits.

### Required tests

Under `tests/pubsub`:

- two authenticated publishers using the same application-envelope MessageId remain distinct at mesh dedup;
- invalid-signature traffic cannot poison the duplicate cache against later authentic traffic;
- unauthorized original publisher maps to Ignore without application delivery;
- objectively malformed/invalid traffic maps to Reject;
- authorized traffic propagates and delivers according to the frozen policy.

### Exit gate

Broadcast and direct semantics are independently functional and do not substitute for each other.

**Met.** Every clause of the implement list is exercised over loopback TCP
between real peers, and the frozen values are byte-compared against
`fixtures/gossipsub/` rather than re-derived.

- **Signed GossipSub, strict validation.** The behaviour is built
  `MessageAuthenticity::Signed` with `ValidationMode::Strict` and
  `validate_messages()`, so every message reaching the application has an
  authenticated source and must be reported exactly once.
  `invalid_signature_traffic_cannot_poison_the_cache_for_authentic_traffic`
  drives a peer that signs nothing while claiming another's identity, from
  a raw backend with validation disabled — the only way to emit what a
  conforming node cannot.
- **Frozen `GossipSubMessageIdV1`.** `mesh_message_id` is tested against
  the frozen vector without a Swarm, and
  `the_frozen_vectors_keep_two_publishers_and_two_sequences_apart` holds
  the two inputs distinct. The application envelope ID is never an input:
  two publishers may legitimately choose the same 128 bits.
- **ChannelId → topic derivation.** `topic_key_v1` reproduces every frozen
  vector, and `the_frozen_case_twin_is_a_different_topic` pins case
  sensitivity. The reverse map is total for every topic this node
  subscribed to, so a channel is never guessed.
- **ADR-0029 mapping.** Reject:
  `a_signed_but_malformed_envelope_is_reject_and_does_not_wedge_later_valid_traffic`.
  Ignore: `an_unauthorized_publisher_is_ignored_not_delivered_and_not_relayed_further`,
  four peers because the claim has three parts — not delivered at the
  neighbour, not forwarded to the peer behind it, and the honest relay not
  penalised. Accept: the same test's positive control.
- **Join/leave and local subscription state.**
  `the_last_leave_on_an_undesired_channel_drops_the_backend_subscription`
  and `leaving_a_desired_channel_keeps_the_mesh_warm` are twins, each
  failing the other's mutation;
  `only_the_joined_session_of_two_is_delivered_to` and
  `a_desired_channel_with_no_join_delivers_nothing_and_replays_nothing`
  hold delivery to explicit joins.
- **Resource and backpressure limits.** `a_broadcast_flood_does_not_wedge_the_direct_path`,
  `a_broadcast_to_many_sessions_cannot_overrun_the_outbox`,
  `a_full_session_queue_drops_for_that_session_and_the_mesh_still_forwards`,
  `repeated_unreachable_publishes_cannot_grow_the_outbox` and
  `a_final_leave_closes_the_session_queue_and_a_partial_one_does_not`.
- **Exit gate.** `broadcast_and_direct_are_independently_functional`.

**Three limits, stated because a `Met.` block that omits them is worse
than no block.**

- **The demotion layer is not isolable end to end.** `set_trust` closes a
  demoted peer's connection, blacklists it, and updates the broadcast
  trust copy; removing the third leaves
  `revoking_trust_stops_broadcast_delivery` passing, which mutation
  confirmed. The test proves the OUTCOME, not which layer produced it.
- **A literal `(source, sequence)` cache collision is not constructible.**
  `sequence_number` is assigned inside the backend, so no publisher
  chooses it and the exact pair a genuine publisher will next use cannot
  be forged from outside. What is observable — and tested — is that
  forged traffic bearing a publisher's identity does not stop that
  publisher's real message being delivered.

  The MECHANISM that makes this hold is upstream of the cache entirely:
  signature verification runs in the GossipSub codec's decoder, so a
  message that fails it becomes an invalid-message event with no source
  and no sequence number, and the behaviour that owns the duplicate cache
  is never reached. A forgery therefore cannot occupy an entry under ANY
  id — stronger than an ordering, and the reason the wire test cannot see
  it. Since that is a property of a dependency's internals, no test of
  ours can assert it and no version pin describes it:
  `tools/checks/check_gossipsub_rejects_bad_signatures_at_decode.sh`
  fails if an upgrade moves it.
- **Only the Accept arm of the validation report is verified.**
  Suppressing the report on Accept fails the four-peer control, because
  forwarding is what reporting Accept releases; suppressing it on Reject
  or Ignore is invisible end to end, since the unreported message occupies
  backend cache and blocks nothing.

**Deferred, with the stage that owns each.** The broadcast
`message-received` local delivery shape, `broadcast_reachability`, and
session-disconnect cleanup — a session's joins end through its own leaves, which the in-process binding sends on disconnect; the substrate's session release ends leases only —
all go to **Stage 13**, the daemon and desktop IPC v2. That is where a
client session first exists to disconnect and an admin surface first
exists to read a counter; Stage 8 is the endpoint-directory protocol and
has neither. `testing.md`'s reply-after-leave case goes to Stage 16 with
the bridge: `ReplyRoute::Broadcast` needs a session field before that
question can be asked.

## 11. Stage 8 — endpoint directory

### Inherited obligation: bind the source endpoint to the caller's lease

Carried forward from Stage 6 by an explicit maintainer decision recorded on PR #38, not by oversight.

Stage 6 enforces that a frame's `source_endpoint` names a lease the node actually holds, so an invented label is refused. It does **not** derive the source from the *caller's* lease: `configure_direct` leases every enabled endpoint, so a caller may name any configured one, have that endpoint's outbound policy applied, and be observed by the remote as that sender.

That gap is unreachable in Stage 6 — the runtime handle is the only caller and owns every endpoint, so "caller A names endpoint B" has no second party — and becomes real the moment IPC sessions exist, which is here. The property already exists one layer up: `local-client-api` derives the source endpoint from the lease and offers no API accepting one (Stage 1). This stage wires that boundary to the transport.

The shape: `send_direct` takes session or lease context and constructs or overwrites `source_endpoint` from it, rather than trusting the supplied frame. `contracts/ENDPOINTS.md` outbound step 1 and AGENTS.md §5 are the governing text.

### Implement

```text
/interweave/endpoints/1.0.0
```

Requirements:

- trusted peer only;
- explicit `advertise: true` only;
- active endpoint leases only;
- at most 32 entries;
- grammar validation;
- TTL clamping and local-receipt aging;
- local sorting of valid unsorted responses;
- no identity or authorization semantics.

### Exit gate

Remote route discovery works without entering peer discovery, GossipSub, or Kademlia state.

Flip to `active`: the directory-response shape in `contracts/schemas/endpoints` (ADR-0049).

**Met.** Both halves shipped over loopback TCP between real peers under
`tests/endpoint-routing`, and the directory frame is byte-compared against
`fixtures/endpoints/endpoint-directory-v1-frame.json` rather than
re-derived.

- **The inherited obligation, closed as an unforgeable capability.**
  `send_direct` takes the `EndpointLease` that `claim_endpoint` returned,
  and `EndpointRegistry::holds_lease` verifies its 128-bit epoch against
  the live lease, so a caller sends only as an endpoint it actually
  claimed — `ENDPOINTS.md`'s "callers cannot spoof another local
  endpoint". `configure_direct` no longer auto-leases; a session claims
  one exclusively. `a_send_is_as_the_leases_endpoint_never_the_frames`,
  `a_lease_with_the_wrong_epoch_cannot_send`,
  `an_enabled_unleased_endpoint_is_no_route_until_claimed`, and
  `release_frees_the_endpoint_and_invalidates_its_lease` cover it, each
  with its mutation.
- **Trusted peer only, active advertised admissible routes only.**
  `advertised_for` lists an endpoint only when enabled, `advertise:
  true`, actively leased, and admissible for the querier under its inbound
  narrowing. Over the wire,
  `a_trusted_peer_learns_only_active_advertised_admissible_routes` is one
  test whose endpoints cover three of the four: unadvertised, unleased
  and excluded by policy, beside the one listed. In the registry each of
  those three has a unit test named for the endpoint it must not list.
  `enabled` has none of its own, there or over the wire, because no
  reachable state isolates it: a claim on a disabled endpoint is refused
  and disabling revokes the lease, so a leased endpoint is always
  enabled, and no test fails if the term is removed from the filter;
  `a_disabled_endpoint_is_not_listed` pins the outcome through the
  revocation (corrected 2026-12-07: this bullet said "one test per
  conjunct" of the one socket test, which holds no disabled endpoint).
  The query is refused locally for an untrusted peer
  (`querying_a_peer_you_do_not_trust_is_refused_locally`) and the rate is
  charged for every trust-admitted query
  (`a_disabled_directory_still_charges_the_query_rate`).
- **At most 32, grammar-validated, sorted, TTL-clamped from local
  receipt.** The codec refuses a bad grammar or an over-count frame
  (`endpoints_codec` unit tests); `validate_response` refuses more than 32
  or a duplicate and sorts an unsorted unique list; `clamp_ttl` is
  `min(remote, local, 300000)` from receipt, `generated_at_ms` never an
  input. `the_largest_legal_directory_crosses_the_wire`,
  `a_hostile_response_is_a_violation_and_an_unsorted_one_is_sorted`,
  `generated_at_ms_is_wall_clock_not_monotonic`.
- **Bounded, and configurable.** The requester bounds outbound queries
  (64 total, 4 per peer); the responder bounds concurrent responses at the
  configured in-flight ceiling, reserving a slot for every queued response
  including a refusal. The profile's `max_queries_per_minute_per_peer`,
  `max_inflight_queries` and `cache_ttl` are parsed, validated and
  applied, and a reload updates the budget and re-clamps cached entries in
  place. `the_configured_query_rate_is_honoured`,
  `the_profile_cache_ttl_reaches_the_requester_cache`.
- **Exit gate.** `route_discovery_touches_no_broadcast_or_discovery_state`
  and `the_directory_never_originates_a_dial`.

**Two limits, stated because a `Met.` block that omits them is worse than
no block.**

- **The responder's coarse `Unauthorized` arm is not reachable end to
  end.** An untrusted or infrastructure-only peer cannot hold an inbound
  connection at this stage, so the socket closes before a query — the
  connection layer performs the directory's exclusion for it (ADR-0036).
  Disclosure is prevented regardless by `advertised_for`'s own trust
  filter, which IS unit-tested
  (`an_untrusted_querier_is_shown_nothing`). The infrastructure-peer path
  that would exercise the responder's rate charge needs the relay stack
  (Stage 11).
- **The per-peer query rate is verified only through a served or disabled
  directory.** The 12/minute bound is unit-tested in `transport-runtime`;
  end to end the requester cache answers repeat queries to one responder,
  so a burst reaches the responder only when it does not cache — which is
  what `a_disabled_directory_still_charges_the_query_rate` and
  `the_configured_query_rate_is_honoured` use.

**Deferred, with the stage that owns each.** The IPC session and admin
surfaces — `LocalDataSession`, `LocalAdminPort`, `EndpointRegistry`'s
`default_endpoint`/`set_default`/`set_enabled`, and the directory cache's
admin introspection — go to **Stage 13**, the daemon and desktop IPC v2,
where a client session and an `admin.*` surface first exist. Stage 8
wired the lease boundary through the neutral `EndpointLease` capability,
not through `LocalDataSession`, which is why that type is still unwired.

## 12. Stage 9 — discovery framework excluding Kademlia

### Activate

```text
crates/discovery/static
crates/discovery/cache
crates/discovery/mdns
```

Implement `DiscoveryManager` first, then providers one by one.

### Required common conformance

Every DiscoveryProvider implementation must pass `tests/discovery-conformance` for:

- start/shutdown;
- bounded event stream;
- normalized candidate output;
- duplicate/update/expiry behavior;
- health reporting;
- no trust grants;
- no application messaging;
- no ownership of dial policy.

### Exit gate

Static, cache and mDNS providers compose correctly and cannot bypass trust/ConnectionManager.

Flip to `active`: `contracts/schemas/discovery` (ADR-0049).

**Met.** The three providers ship under `crates/discovery/{static,cache,mdns}`,
the manager is `transport-runtime`'s pure `discovery` module, and every
claim below is a named test under `tests/discovery-conformance` or beside
its source.

- **Every provider passes the shared suite, and the suite catches a
  provider that does not.** All fourteen `DISCOVERY-CONFORMANCE.md` tests
  are written once over a `Subject` trait and applied to all three —
  `every_provider_passes_the_shared_suite`. That alone would be worth
  little: a generic suite passes for a stub. So the crate also carries a
  `MisbehavingProvider` that emits before start, ignores the batch bound
  and keeps emitting after shutdown, and asserts the suite CATCHES each —
  `the_suite_catches_a_provider_that_emits_before_start`,
  `…that_ignores_the_batch_bound`, `…that_emits_after_shutdown`. The
  suite's own mutation check is part of the suite.
- **The suite requires an emission rather than validating one if it
  happens.** This is a correction, and it is recorded because the earlier
  version of this block cited the suite as evidence it could not carry.
  Each subject owned a `Box<dyn DiscoveryProvider>` and a function
  pointer, and mDNS learns exclusively through `push_discovered` on its
  concrete type — so its `observe` was a no-op, it emitted nothing, and
  every assertion nested inside `for event in drain_events(..)` was
  reached zero times. **An mDNS provider emitting no candidates at all
  passed all fourteen checks**, while "normalized candidate output" is a
  mandatory guarantee. Each subject is now a concrete type behind a
  `Subject` trait with a working input adapter — including
  static-bootstrap, whose reload path through `set_entries` was equally
  inert — and every check asserts that the event it is about actually
  occurred **and was about the observation**. `observe` returns the
  input tuple rather than a bare boolean, because knowing an observation
  happened proved only that an emission was required, not that it
  concerned the thing observed: a provider could turn an observation of
  P1 at one address into a valid, correctly-attributed candidate for P2
  at another and pass the entire suite.
  `the_suite_catches_a_provider_that_fabricates_an_unrelated_candidate`
  and `…that_expires_the_wrong_peer` make both permanent, and restoring
  the no-op adapter fails **four** of the fourteen —
  `provider_emits_normalized_candidate`,
  `provider_handles_duplicate_observation`,
  `provider_handles_candidate_update` and
  `provider_expires_when_semantics_support_ttl`.

  **The count is measured, and it was wrong here once.** This block
  claimed three, and at the closure it was ONE: `StaticSubject::observe`
  returned the very address `new()` had seeded and `start()` had already
  emitted, so `set_entries` diffed to empty and queued nothing, and the
  checks were satisfied by the leftover start event. The static half of
  the repair was therefore inert in exactly the way the mDNS half had
  been — the defect this block describes, surviving inside the sentence
  claiming it was fixed. Giving `observe` an address that differs from
  the seed, and matching an emission to its observation by peer AND
  address rather than peer alone, is what takes it from one to four.
  Anyone changing this suite should re-measure rather than trust the
  number: run each check against a subject whose adapter has been
  reverted to a no-op and count what fails.
- **Composition merges by PeerId and keeps provenance.**
  `the_three_providers_compose_into_one_candidate_set`;
  `a_candidate_survives_one_providers_retraction_when_another_still_vouches`
  is the address-lifetime rule — an address dies when no live source
  supports it, not when one withdraws;
  `a_long_running_node_keeps_its_configured_and_announcing_candidates`
  covers the configured-entry retention;
  `one_provider_cannot_speak_for_another` is the provenance refusal.
- **Health aggregates as DISCOVERY.md L105-109 specifies.**
  `starting_a_provider_makes_discovery_healthy_at_the_manager`,
  `a_quarantined_cache_reports_degraded_at_start`, and
  `aggregate_health_survives_one_degraded_provider` — one degraded
  provider does not make the node look broken.
- **The exit gate, over real sockets.**
  `a_discovered_candidate_cannot_bypass_trust_or_the_connection_manager`
  starts two real `SwarmRuntime`s on loopback, has
  `StaticBootstrapDiscovery` produce a perfectly good candidate for a
  reachable listener, and asserts the untrusting node neither remembers
  the address (`add_address` returns false: `learn_address` is keyed by
  trust class) nor can dial the peer. The positive control is in the same
  test — the same flow, a node that trusts the listener, which connects.
  Without it the assertions would prove only that the setup was broken.

Three limits, stated because the tests cannot reach past them.

- **The mDNS multicast MECHANISM was not built, `mdns` is not on the
  libp2p feature list, and `DISCOVERY-CONFORMANCE.md` was amended to
  defer its multicast tests to Stage 11 rather than leave a normative
  requirement quietly unmet.** At the stage's close, enabling it pulled
  `libp2p-mdns 0.48`, which pinned `hickory-proto 0.25.x`, carrying
  RUSTSEC-2026-0118 and RUSTSEC-2026-0119 with no upgrade available
  inside that line — `check_dependencies.sh` failed, and §8 makes that a
  gate rather than a warning. That blocker is retired: the `libp2p 0.57`
  bump (below, "the unlock") has since been taken, and what keeps the
  mechanism unbuilt today is the stage decision that sequences it, not
  the advisory. So `crates/discovery/mdns` ships its **normalization half
  only**: PeerId grammar, address bounds, dedup, expiry and the degraded
  report, driven by pushed observations rather than by a socket. The
  degraded arm is real (`a_quarantined_cache_reports_degraded_at_start`'s
  sibling, `aggregate_health_survives_one_degraded_provider`, drives
  `report_backend_down`); the discovering arm has never seen a multicast
  packet. **The exit gate's "mDNS provider composes correctly" is met for
  the provider and NOT for LAN discovery**, and anything that reads this
  stage as having proved LAN discovery is reading it wrong.
  **The unlock exists, measured 2026-09-19 at Stage 11's close of its
  list, and it is a libp2p major bump.** `libp2p 0.57.0` moves
  `libp2p-mdns` to 0.49.0 on `hickory-proto ^0.26` and `libp2p-dns` to
  0.45.0 on `hickory-resolver ^0.26`, and the resolved graph carries
  `hickory-proto 0.26.3`, past both advisories — so `mdns` AND `dns` (the
  other absent feature, which had no owner and was blocked by the same
  crate) come in together. First measured in a scratch worktree and since
  taken on its own pull request, where the costs below were paid as
  recorded:
  the bump costs (a) re-vendoring `libp2p-autonat` at 0.16.0 with
  ADR-0051's patch re-applied by hand — 0.16 has no re-test path and its
  server `Event` no dial-back outcome, and its RNG type and protobuf
  crate changed under the hunks (Decision 8); (b) sixteen compile errors
  in the transport crate alone before its tests — the request-response
  `Codec` trait drops `async_trait`, `relay::Event` gains
  `StatusChanged`, identity types move to `libp2p-identity 0.3` — plus
  whatever the test crates add; (c) a yanked `chacha20` in the new
  graph that `cargo deny check advisories` refuses and `cargo update`
  cannot name unambiguously; and (d) re-measuring every crate fact the
  Stage 11 records pin by version and line — the relay's admit-one-more,
  DCUtR's retry on dial failure, request-response's connection choice,
  the yamux guard. It was a PR of its own under Stage 11's dependency
  discipline, opened on the owner's word rather than folded into
  another, and it carried one cost the measurement had not predicted:
  the frozen spike harnesses path-depended on production crates, so the
  root move pulled a second `libp2p` major into locks pinned at the
  first — the frozen-spike rule in `SPIKES.md`'s preamble is what that
  produced.
- **The manager is a library, composed in tests.** There is no
  `SwarmRuntime` task driving it and no production holder; plan §15 is
  where TransportRuntime constructs one. The `stage-12` entries in
  `tools/checks/domain_fn_exempt.txt` are that gap written down, and they
  were re-dated at this closure because their previous reason — "the
  conformance suite composes the manager" — was wrong about what counts:
  that check strips `#[cfg(test)]` and excludes `tests/` wholesale.
- **`protocol_observations` were left empty at this closure**, per the
  Stage 10 deferral that stood at the time. Stage 10 decided the mapping
  (`kademlia-integration.md` §7, 2026-08-30) and `PeerCacheDiscovery` now
  fills them; the sentence is kept in the past tense because this block
  records what Stage 9 proved, not what is true today.

## 13. Stage 10 — Kademlia

### Prerequisite

**SPIKE-003 ran and closed on 2026-08-30: PASS FOR THIS STAGE.** It does
**not** close ADR-0034's v1 release gate — two required evidence items
are unmet, and both need infrastructure the spike does not have:
server-mode reachability evidence is not consumed (AutoNAT and Relay were
absent from the libp2p feature list when the spike ran — SPIKE-004), and
single-path capture
is not shown to be reduced (measured against controls; no capture was
observed at all, so the comparison cannot speak for the option).
Implementing this stage is unlocked; shipping configured entries
default-enabled is not.

Measured against `libp2p 0.56.0` with the `kad` feature. Record and
reproducing harness in
[`spikes/spike-003/`](../../spikes/spike-003/README.md); verdict and
findings in [`SPIKES.md`](./SPIKES.md). **Seventeen findings bind this
stage**, five of which say the gate cannot be written the obvious way and
three of which name API changes the production crates need. One reorders
the work:

> **Do not begin by enabling the feature.** The production
> `OutboundAdmission` refuses every dial carrying no root admission
> ticket, and every Kademlia query dial carries none — the spike measured
> this at the `handle_pending_outbound_connection` hook rather than
> inferring it. Turning `kad` on before the gate can admit a
> behaviour-originated dial *through* `PolicySnapshot::admit` under
> `DialOrigin::KademliaQuery` produces a subsystem whose every query dies
> at the first hop it lacks a connection for, silently. (SPIKE-003 wrote
> "surfaces as an ordinary dial failure"; SPIKE-004 measured that it
> surfaces as nothing — the Swarm discards the denial of a
> behaviour-originated dial, so Stage 11 owes a record at the gate.)
> Extend the gate first; the spike's `PolicyAdmit` mode is a measured
> proposal, not production code.

Two more that reading the design would not predict. A **routing insertion
starts one query nobody asked for**, and it dials — so the provider's
budget must account for it, and policy installed after seeding is
installed after the dial it meant to govern. And under
`BucketInserts::Manual` a **seed node routes nobody**: inbound
connections insert nothing, so a bootstrap hub answers every query with
an empty list until the provider admits the peers that dialled *it*.
`kademlia-integration.md` §7's admission pipeline reads as an outbound
story; the inbound direction is what a bootstrap node lives on.

**Server-mode reachability evidence is NOT validated.** AutoNAT and Relay
were absent from the libp2p feature list when the spike ran, so it could
not consume the AutoNAT-verified-or-relay-reservation rule this stage's
§14 requires. Stage 11 has since compiled both, which changes nothing
about what this spike established.
SPIKE-004 is where that arrives. Do not treat it as proved.

**The capability-observation mapping is DECIDED (2026-08-30). This
prerequisite is closed.** It is kept here rather than deleted because the
stage's remaining work inherits the decision, and because a reader who
came for the prerequisite needs to be told it was met rather than left to
infer it from silence.

The mapping is stated in `kademlia-integration.md` §7 and repeated in
`providers/peer-cache.md`: a stored observation is
`(protocol_family, wire_major, network_hash, role)` and a
`ProtocolObservation` carries one `protocol_id`, so the four are encoded
AS the derived server protocol string,
`/interweave/kad/<wire_major>.0.0/<network_hash>`, with `role = server`
implied by presence and the minor/patch always zero. `PeerCache::candidates`
fills the field, `PeerCacheDiscovery::add_hint` parses the exact grammar
back, and both directions are round-tripped against
`fixtures/kademlia/kad-network-namespace-v1.json` rather than against
each other.

The consequence that motivated the prerequisite no longer applies: a
targeted lookup built on the empty set read as "no peer supports this"
and silently degraded to no targeting at all.

### Activate

```text
crates/api/kademlia-control-api   # ACTIVE
crates/discovery/kademlia
```

The Swarm-owned driver remains in `crates/transport/libp2p`.

### Implement

- private project-specific protocol namespace;
- client/server modes;
- manual trusted routing-table admission;
- Identify capability bridging;
- bootstrap/query progress;
- targeted lookup only with locally computable fresh server-capability evidence;
- bounded random exploration;
- effective target bounded by trusted population/max routing peers;
- no-progress saturation/backoff;
- Kademlia-originated dials through root DialAdmissionGate.

### Explicitly do not implement

```text
provider/value records
ChannelId records
EndpointId records
trust/membership records
application messages
```

### Tests

SPIKE-003 evidence converts into permanent cases: namespace derivation
against the frozen golden, manual routing admission, bounded
exploration/saturation, and dial-gate obedience for query-originated
dials.

**Three of the four are NOT under `tests/kademlia`, and should not be.**
This sentence originally said they all would be, which sends an auditor
to a directory holding two files and invites the conclusion that two
cases are missing. AGENTS.md §4 puts a test at the lowest layer that
completely proves the behaviour, and only two of these need two real
runtimes over real sockets. Where each one is:

| Case | Where | Why there |
| --- | --- | --- |
| namespace derivation vs the frozen golden | `crates/transport/libp2p/src/runtime/kademlia_driver.rs` — `the_namespace_matches_every_frozen_vector` | Pure derivation. Reads every vector from `fixtures/kademlia/kad-network-namespace-v1.json` and refuses an empty fixture, so a derivation that agrees only with itself cannot pass. |
| manual routing admission | `crates/transport/libp2p/tests/kademlia_driver.rs` — `a_trusted_server_routes_and_a_client_never_does` | Needs two runtimes: admission turns on Identify arriving over a real connection, and the client half is the control. Covers the inbound direction SPIKE-003's seed-node finding named — the hub routes a peer that dialled *it*. |
| bounded exploration/saturation | provider unit tests, plus `tests/kademlia/tests/overlay_health.rs` | The pacing, backoff and saturation conjuncts are a state machine and belong beside it. Reaching `Healthy` needs a real driver feeding a real provider, which only the suite has. |
| dial-gate obedience for query-originated dials | `crates/transport/libp2p/tests/kademlia_driver.rs` — `the_gate_refuses_the_walks_dial_to_a_stranger`, with `an_exploration_converges_the_star_through_admitted_dials` as the admitted control | A behaviour-originated dial only exists inside a running Swarm. Both directions, because a gate that refuses everything would pass the refusal half alone. |

`tests/kademlia` holds the two cases that are only observable from
outside a single process: the opt-out, and the overlay reaching health
across the port.

### Exit gate

- standard build supports Kademlia;
- explicit `enabled: false` produces zero Kademlia protocol/query activity;
- small trusted overlays can become healthy/saturated;
- autonomous query dials obey root dial policy.

**Shipping configured entries DEFAULT-ENABLED is not a clause of this
stage.** It was, and the first clause read "standard build supports
Kademlia and configured entries default on" — one bullet bundling a
build capability with a shipping decision. The two are answered by
different things and at different times, and bundling them made a gate
this stage could not pass however good its tests were.

The build capability is a Stage 10 property and is met. The default is
**ADR-0034 §7's v1 release gate**, which makes SPIKE-003 a release gate
rather than an implementation prerequisite: the conformance, security
and integration evidence is required before the standard v1 build ships
with the default enabled. SPIKE-003 closed PASS FOR THE STAGE and
explicitly not for that gate — server-mode reachability evidence is
unconsumed (SPIKE-004) and single-path capture reduction is unmeasured.
It additionally needs a composition root to express a default at all,
which is Stage 12.

So the clause moved to where the decision lives rather than being
dropped. **A reader who followed the old text would have concluded Stage
10 can never close**, since no test in this stage can reach the default;
that is a change of substance and it was taken as an explicit owner
decision, recorded here rather than in a `Met.` block, because a gate
that a stage cannot satisfy is a defect in the gate. Stated in the gate
itself so the gate and
`[workspace.metadata.interweave].status` cannot drift apart again.

**Met.** The port ships as `crates/api/kademlia-control-api`, the
provider as `crates/discovery/kademlia`, and the Swarm-owned driver in
`crates/transport/libp2p`. **Every clause of the exit gate above is met
by a named test.** That gate is one clause shorter than the one this
stage opened against: the shipping default was split out of it and moved
to ADR-0034's release gate, for the reasons stated with the gate itself.
Read this block together with that split — the closure rests on both.

- **The opt-out produces nothing, and each half carries a control that
  is verified to FIRE.** `tests/kademlia/tests/opt_out.rs`: a disabled
  profile answers no Kademlia command, beside an enabled node that must
  answer the same one, and advertises no DHT protocol — read off the
  wire from a third party's Identify rather than from local
  configuration. The first version of the second test inferred the
  advertisement from whether another node routed the subject; that
  passed under mutation, because a peer can fail to route for reasons
  that have nothing to do with the protocol list. Inferring from a
  consequence was the wrong instrument.
- **A query dial obeys the root gate in BOTH directions.**
  `the_gate_refuses_the_walks_dial_to_a_stranger` and
  `an_exploration_converges_the_star_through_admitted_dials`. Only the
  pair is evidence: a gate that refused everything would pass the
  refusal alone. This is the clause SPIKE-003 reordered the stage
  around — the feature could not simply be switched on, because every
  query dial is behaviour-originated and carries no admission ticket.
  SPIKE-003's other unpredicted finding is covered beside it: under
  `BucketInserts::Manual` an inbound connection inserts nothing, so a
  bootstrap hub would route nobody, and
  `a_trusted_server_routes_and_a_client_never_does` has the hub routing
  a peer that dialled *it* — the direction §7's admission pipeline reads
  as an outbound story.
- **A small trusted overlay becomes healthy, and that test is the only
  place the port's two halves run against each other.**
  `tests/kademlia/tests/overlay_health.rs`. Everything else tests one
  side against the port's DEFINITION, so a driver that emits an event
  the provider mis-reads satisfies both suites. **Its bounds are part of
  the claim**: it proves the driver-to-provider direction — drop the
  ingest and health never arrives — and does NOT prove the provider's
  commands are what convergence depends on, because the library's own
  automatic bootstrap finds the third node whether or not any command is
  delivered. A three-node star rather than a pair because with one
  trusted peer the provider is target-satisfied the moment that peer is
  routed and never explores; the two-node version passed with every
  command discarded.
- **The build supports Kademlia.** The port, the provider and the driver
  are exercised against real nodes in
  `crates/transport/libp2p/tests/kademlia_driver.rs`.

**What this closure does NOT clear**, and the reason the split was made
rather than the clause quietly dropped: shipping configured entries
default-enabled remains blocked on **Stage 12** composition — nothing
constructs a provider, so there is no site where a default could be
expressed — and on **SPIKE-004**, which supplies the server-mode
reachability evidence ADR-0034 requires and which SPIKE-003 could not.
A later stage AND a later spike. Stage 10 closing is not evidence for
either, and no build may ship the default on until both land.

What the stage did NOT establish, beyond that clause: **server-mode
reachability evidence is not validated at all.** AutoNAT and Relay were
absent from the libp2p feature list for the whole of Stage 10, so §14's
AutoNAT-verified-or-relay-reservation rule was never exercised here.
Nothing in this block should be read as evidence for it. Stage 11 has
since compiled both, which changes nothing about what Stage 10 proved.

### Why the shipping default was never reachable here

The gate above records the split; this records the fact underneath it,
which outlives the amendment and is the thing a Stage 12 implementer
needs.

**`KademliaDiscovery` is constructed nowhere outside its own crate.**
The provider and the Swarm-owned driver each implement
`kademlia-control-api` and are each tested against it; no production
code connects one to the other. The transport runtime owns the driver
and emits `SwarmEvent::Kademlia`, and nothing consumes those events as a
provider. That is what a neutral port is for and what composition is
for, not an omission in this stage — but it means anything phrased about
PROVIDER state has no production path to observe it, and a *default a
user configures* has no site to be expressed at.

`tests/kademlia/tests/overlay_health.rs` joins the halves by hand, which
is enough for a clause about behaviour and cannot stand in for the
composition root a default needs. That is the whole distinction between
the clauses this stage met and the one that moved.

## 14. Stage 11 — mandatory Internet connectivity

### Prerequisite

Run and close **SPIKE-004**. **Phase A closed 2026-09-01: PASS FOR
IMPLEMENTATION.** The work below is authorized. What was NOT authorized
until the closing record of 2026-09-27 (below) is calling the stage complete — phase A ran on one machine over
loopback, so the exit gate's NAT/relay/hole-punch matrix was unmet (the
NAT row has since been ruled satisfied; see the 2026-09-09 ruling below,
and the relay and hole-punch rows remained unmet until phase B's node
rows of 2026-09-26) and
**phase B is required before stage closure**: a public VM and
home/symmetric/carrier NAT (the NAT row of this item is the one ruled
satisfied below; the public VM and the carrier's CGNAT are its
deferrals), two independently operated relay/probe
services, **relay loss and capacity denial**, interface change,
hole-punch success rates, measured resource cost against the default
budgets. That is six items,
matching `SPIKES.md` in content as well as count. It did neither until
2026-09-08: the capacity-denial row was missing entirely, so a reader
who counted here got five, and the first item read "real and carrier
NAT" — dropping the public VM, which is the half of that item this
stage's own deferral discussion turns on.

**AN OWNER DECISION WAS TAKEN ON 2026-09-09, and it is recorded here
because `SPIKES.md` points at this section for it.** The ENVIRONMENT for
the NAT rows now exists at
[`spikes/spike-004/phase-b/`](../../spikes/spike-004/phase-b/README.md) —
containerised, two NAT domains, with BOTH halves of RFC 4787's
classification MEASURED — the mapping class, chosen with nftables, and
the filtering class since `filter.sh`. Measured rather than configured
for the filtering half's default row, where the absence of a rule IS the
row: masquerade's own reverse path is already address-and-port-dependent,
and the harness's two other filtering modes exist so the classifier has a
positive control for each branch rather than one reachable answer. It
closes none of the six by itself. The question put to the owner was
whether the exit gate's NAT row can be satisfied by a containerised matrix
with the population claim, the public VM and a carrier's CGNAT explicitly
deferred — the filtering half was on that list and is not any more — the
shape Stage 9 used for mDNS and Stage 10 for the release gate.
**The ruling: yes, with those three deferrals recorded.** The NAT row of
the exit gate is satisfied by that matrix, measured in both halves RFC
4787 defines. The three deferrals are what was carved OUT of that row and
carried forward as named limits rather than discharged: the public VM
and a carrier's CGNAT are the parts of item 1 above that the same item
also names and a container is not, and hole-punch success rates against
NAT as deployed are item 5, which the row never claimed. **So the ruling
satisfies the NAT row of item 1 and touches no other item**: two
independently operated relay and probe services,
relay loss and capacity denial, network-interface change, success rates
and resource cost against the default budgets are all still phase B —
success rates appearing both as a deferral out of the NAT row and as an
open item, because it is both — so the stage still cannot close on this
evidence alone. It can
close on it once steps 3 through 10 land and the remaining five are met
or deferred with the owner's explicit go-ahead, which is a separate
decision and is NOT taken here. No row other than the NAT one is marked
met.

**The other five ran as node rows on 2026-09-26** (#127, ef09e31a; the
verdict is in `SPIKES.md` beside the 2026-09-09 ruling): two relay and
probe services PASS, with operational independence carried as a named
deferral beside the public VM; relay loss PASS; capacity denial PASS;
network-interface change MEASURED and NOT MET — the contract's rebuild
did not happen, the rules that close it are decided in
`transport/libp2p/CONNECTIVITY.md` §14 and built by p2p-network-dev's
code PR, and the row is met when that PR lands and the row re-runs;
hole-punch success rates MEASURED against two built classes (eim 10 of
10, eds 0 of 10), the wild-population rate still the deferral named
above; resource cost MEASURED within the default budgets. So the stage
still cannot close: one row is not met and four deferrals stand — the
wild-population hole-punch rate, the public VM, a carrier's CGNAT and
independently operated services. **Phase B closed (record of 2026-09-26, effective on its landing):** the row was
corrected and re-run at #129's final runtime code (pin 36fd72a2, log
3e3edb4d — both relay connections closed at the removal, both
reservations rebuilt within 55 s of the reconnection, a dialer through
a relay reached the client), and the owner deferred the four limits
(GZCoord `01a0df6c-60fd-7efb-9561-edd93bff9802`), carried as named
limits; the closing record is in `SPIKES.md` beside the verdict. What
remained for this stage was its own closure, decided here against the
exit gate with those limits in view — not taken by the phase-B record,
taken below (2026-09-27).

**Stage 11 — CLOSED (2026-09-27, architect-cto, on the owner's word
"close stage 11"; the owner approves the record by landing it).**
Against the exit gate, with the limits in view: the mandatory
NAT/relay/hole-punch matrix passed as SPIKE-004 phase B — the NAT row by
the containerised matrix measured in both RFC 4787 halves (ruled
2026-09-09), the other five as node rows at the shipping substrate
(#127, ef09e31a; the interface-change row re-run and met at #129's final
code, 36fd72a2, log 3e3edb4d), phase B closed by the record of
2026-09-26 (#130) — with four owner-deferred limits carried as named
limits, not discharged: the hole-punch success rate against the NAT
population in the wild, a public VM, a carrier's CGNAT, and
operationally independent relay and probe services; beside them, the
limits the evidence itself states and this record carries by pointer,
not by paraphrase — `spikes/spike-004/phase-b/README.md` §What the node
rows do not establish (a mixed NAT pairing, QUIC, a punch's direct
connection crossing the routers' public addresses, real interface-change
events) and SPIKE-010's five (IPv6, a real LAN, real hardware, a real
path element, the flood row's per-record time) — and one question the
phase-B record left to the owner and this record carries OPEN: whether
the interface-change row, a container network disconnect rather than an
interface on hardware, is a fifth named limit. Steps 3 through 10
are built and their evidence is the `Met.` block below; the five
obligations are met — `mdns` MET 2026-09-27 (SPIKE-010 PASS, #131),
`dns` BUILT 2026-09-20, the behaviours gated off behind `ClassGated<B>`,
the infrastructure-only state decided with step 3's adapter, the
spike-lock drift check DONE 2026-09-19. **One fact the stage move itself
surfaced** (`check_domain_fns_are_called`, red on this PR's first head):
seventeen public runtime functions in `crates/transport/runtime` were
exempt from the caller guard "until stage 11, first read by the
reachability stack" or "by AutoNAT and relay selection", and Stage 11
read none of them by that name. Settled by p2p-network-dev on this PR
(60e4ac2a, d83c37db): none was a rule Stage 11 failed to read — eight
are read in production through a loaded snapshot or inside the policy
itself (the ledger names each call site), one — the policy's `prune` —
is the tables' own maintenance and is now crate-visible (dcbffc6b), and
eight are status introspection
whose reader is Stage 12's status surface, re-dated to stage-12 with
that reader named — and Stage 12's exit gate now owes that reader
explicitly (§15: the status surface exposes the dial gate's
introspection beside the `ConnectivitySummary`), so the re-dating is not
a promise the plan never made. AutoNAT and relay selection never needed
the backoff state directly: every command-path dial passes `admit`,
which reads the peer backoff and the address state, and a
behaviour-originated dial passes `admit` for the peer backoff and the
established hook's address check for the rest. **What this closure does NOT clear.** ADR-0034 §7's v1 release gate stays a separate decision: phase
B's rows are server-mode reachability evidence on a chosen matrix, and
the limits above — the four deferrals, the two pointed-to lists and the
open fifth — name what they are not; the release gate consumes them with
those limits stated, and this closure does not take it. Three halves of
`transport/libp2p/CONNECTIVITY.md` §25 the Tests section deferred to
phase B did not run there and stay open: item 1's "still maintain
configured warm relay policy" while directly reachable (the only
verified nodes were the two relays, verified by each other's probe),
item 7's evidence half (distinct authorized servers and expiry: the
relays ran with a single AutoNAT server, `--distinct 1`, and no row
observed a TTL), and item 13's evidence half (the interface-change
client was never verified public, so a change had no evidence to
invalidate and no target to raise). Nothing turns a parsed profile's `transport.connectivity` block into
a constructed behaviour yet; that is Stage 12's composition root, which
this closure opens. Owed after closure and carried, each in its lane:
SPIKE-010's promotion into `tests/discovery-conformance`
(p2p-network-dev, "not run: no multicast domain" where absent); the four
phase-B limits, re-examined when a public VM or a carrier path exists;
the flood row's per-record time under the caps (asserted by nothing,
SPIKE-010's named limit); §25 items 1, 7 and 13's unrun halves; the
eight stage-12-dated introspection functions above, read by the status
surface's introspection the same gate requires; the
connectivity contracts' flip to `active`, named in Stage 12's exit gate
behind a computed `ConnectivitySummary` and a `PeerPath`
schema-agreement test. The
connectivity contracts do NOT flip to `active` with this record, and the
exit gate's `Met.` block says why.
`workspace.metadata.interweave.status` moves to `stage-12-composition`
and its three prose copies follow, checked by `check_stage_status.sh`;
Stage 12's two preconditions (the DNS transport, MET 2026-09-20; the
root address-class funnel, MET on #111) are met and its in-boundary
learn command is still owed there.

**The public-VM row ran on 2026-12-05 (architect-cto; the owner
approves this reading by landing it).** The closing record above
carries "a public VM" as one of four limits, to be re-examined when a
public VM exists. A relay ran for the row on a VM with one TCP port
forwarded from a public IPv4 address: p2p-network-dev ran it on the
owner's word of 2026-11-29 (#842, c70433c4d), and the record is
[`spikes/spike-004/public-vm/README.md`](../../spikes/spike-004/public-vm/README.md)
with its transcripts. That word covered a throwaway relay, removed
after the run; it made no host a standing relay. **The reading: the
limit is narrowed, and it is not discharged.**

- *What the row shows.* A relay on one TCP port forwarded from a public
  IPv4 address, declaring that address under ADR-0035's section "A
  relay server on an operator-declared address", granted a reservation
  to a client behind NAT on another host, and a dialer whose only route
  to that client was the circuit connected through it: each peer one
  relayed path, no socket between them, unchanged over 8 h 50 min, and
  both reported the loss when the relay stopped. The control is the
  same relay with nothing declared: reached by both peers, no hop
  offered, no reservation, the circuit denied.
- *ADR-0035's five rules.* Rule 2 measured. Rule 1 exercised on its
  accepting side alone. Rules 3, 4 and 5 not measured: the peers were
  given the relay's address by configuration (3), the relay had no
  probe server to ask and so no evidence to withhold on (4), and no
  unauthorized peer was tried (5). ADR-0035's amendment of 2026-12-05
  restates its section to say so.
- *What stays under the limit's name*, each from the record's "What was
  not measured": UDP and QUIC; IPv6; hole punching across NATs (client
  and dialer shared one host and one egress, so the one direct upgrade
  seen was same-host and is no evidence); an AutoNAT positive control
  (no public-addressed peer asked the relay's server, so a NAT'd
  client's failure cannot be told from a server that fails everyone); a
  wrong or stale declaration; application traffic over the circuit.
  One more is this reading's and not the record's: the record's host is
  a VM behind one forwarded port, so a VM that holds its public address
  itself is not what ran.
- *What it does not touch.* The other three limits stand as carried:
  the wild hole-punch population rate, a carrier's CGNAT, and
  operationally independent relay and probe services (this was one
  relay). `CONNECTIVITY.md` §25 items 1, 7 and 13's unrun halves stay
  open, no node in the run having been verified public. ADR-0034 §7's
  release gate is not taken; it consumes this row with the list above
  stated.
- *One follow-up, open.* The relay logged no AutoNAT ask after
  10:41:13Z, for the run's last 8.5 hours, where `AUTONAT.md` §4
  (Amendment 2026-11-14) re-tests a failed candidate at 30 s doubling
  to at most 5 minutes with no end. Either both peers stopped asking or
  later asks failed in a way the server does not log. The record claims
  no defect and neither does this one. It is p2p-network-dev's to take
  as **the AutoNAT re-test follow-up**. As this was written it was
  neither taken nor declined; p2p-network-dev took it on 2026-12-05,
  by its answer of that day, as its next job.

The verdict and its binding findings are in
[`SPIKES.md`](./SPIKES.md); the record is
[`spikes/spike-004/`](../../spikes/spike-004/README.md), numbered F1
through F13 there. These change the order or the content of the work
below and are repeated where they bite:

- **Attribution comes before the features.** Enabling AutoNAT, Relay or
  DCUtR without it means every reservation and probe is refused as
  `KademliaQuery` against the infrastructure the stack needs. The spike
  ran the shipped gate in front of a real relay client and measured
  exactly that, with the relay's trust class as the only variable. This
  is the same shape as SPIKE-003's "do not begin by enabling the
  feature", and it is why the ordered list below now begins with
  attribution rather than with AutoNAT.
- **A gate refusal of a behaviour dial is invisible.** The Swarm
  discards the `Err` from a denied pending hook, so there is no
  `Dialing` and no `OutgoingConnectionError`; only the originating
  behaviour is told, and an observer sees its reaction instead — in the
  spike, a relay listener closing *successfully*. Whatever this stage
  builds at the gate must record its own refusals, because nothing
  downstream will.
- **`AUTONAT.md` §7 is not implemented by the crate**, and the check
  must run at the PENDING hook: the established hook runs after the
  socket is open, which is after the target has been contacted.
- **D1, D2 and D3 sit in already-shipped code**, not in this stage's
  work, and none is reachable in a shipped build today — nothing
  constructs `DcutrHolePunch` or `RelayCircuit`. The features-on change
  removed the second half of that reason: `relay` and `dcutr` are
  compiled now, so absence of code is all that keeps them latent, and
  it lasts only until this stage builds the paths they govern. `DcutrHolePunch` and `RelayCircuit` were both
  admitted for a `ConnectivityInfrastructureOnly` peer; the fix was not
  "add both to the data-plane predicate", because `RelayReservation`
  must stay outside it and D2 differs from it precisely in naming the
  DESTINATION rather than the relay. And `PreAuthAdmission` bucketed a
  relayed inbound by the source PeerId the circuit carries, which is
  the "unbounded pseudo-source bucket" `contracts/CONNECTIVITY.md` §10
  forbids by name. **D2's architecture clarification landed on
  2026-09-03** — ADR-0036's amendment gave the matrix the row it lacked
  — and **all three code fixes landed in step 2** (D1 and D2 on
  2026-09-04, D3 on 2026-09-05), before DCUtR or relayed paths are built
  rather than after. The description above is kept in the past tense on
  purpose: it is what a reader needs to understand why step 2 exists,
  and it stops being true the moment step 2 is read as a record of work
  already done.
- **ADR-0036's inbound relayed clause had no implementation site.** The
  shipped gate was outbound-only, so a relayed inbound was never
  evaluated against the authenticated end PeerId at all. The spike
  measured that the end PeerId and the relay's are both available at
  the destination's established hook, which is where the decision
  belongs; step 7, which built relayed peer paths, made it there
  (`retention_origin` in `dialing.rs`: a relayed connection of either
  direction is judged under `RelayCircuit`, so only a data-plane far
  end is retained over a circuit), and
  `tests/connectivity/tests/relayed_paths.rs` pins it with the
  destination serving probes and circuits.

**And one thing phase A does NOT unlock: the protocol-isolation
correction** — though see the note at the end of this paragraph, because
half of the evidence it says is owed has since landed outside the spike. The exposure invariant below is about what an
infrastructure-only connection is OFFERED — four data-plane protocols
installed uniformly — and the phase-A harness carries none of them. Its
`SpikeBehaviour` is Identify plus the three connectivity behaviours, so
it can show which control protocols such a peer advertises and nothing
about whether ours are withheld from it. That correction needs a node
carrying the data-plane behaviours beside a real infrastructure-only
connection; treat it as evidence still owed, not as a step the verdict
authorized.

**Half of it has since landed, and outside the spike.** Stage 11's
`tests/connectivity/tests/advertised_protocol_set.rs` runs exactly such
a node, over loopback and in CI, with no relay code — an
`InfrastructureSet` is ordinary configuration — and RECORDS what is
advertised in the window before the refusal. It does not assert it: that
emptiness is scheduler-dependent and `CONNECTIVITY.md`'s matrix permits
Identify for this class, so §14 treats it as an observation. What it does not supply
is the RETAINED case, which is what the correction actually needs and
what remains owed.

Server-mode reachability evidence for ADR-0034's v1 release gate — the
item SPIKE-003 could not supply — is still outstanding and belongs to
phase B. Stage 10's `Met.` block says the same from the other side: its
§14 rule was never exercised, because AutoNAT and Relay were absent from
the libp2p feature list.

**The AutoNAT re-test follow-up of the public-VM row: found, ruled and
fixed (2026-12-05, architect-cto).** SPIKE-004's public-VM record
([`spikes/spike-004/public-vm/README.md`](../../spikes/spike-004/public-vm/README.md),
"What was not measured") left one question uninvestigated: its relay
logged no AutoNAT ask after 10:41:13Z, for the run's last 8.5 hours,
where `AUTONAT.md` §4 re-tests a failed candidate with no end.
p2p-network-dev took it the same day. The first of the record's two
readings is the one the mechanism gives: an Identify-observed
candidate aged out of the candidate set one evidence TTL after its
connection's one claim, with the connection still open, and the
re-test schedule ended with it, so a peer whose only candidate was
observed stopped asking. In the run's second pair both peers listened
on loopback alone and had only that. The relay's log names no peer, so
it does not show each peer apart. That was a defect against §4, of every
observed-only candidate whose probes do not succeed, which is what a
profile behind NAT has; it sent fewer probes and exposed nothing. The
rule is architect-cto's of that day and is `AUTONAT.md` §6's Amendment
2026-12-05: an observed candidate lives while a connection that
reported it is open, and ages by the TTL from the last such close; a
failure refreshes nothing. p2p-network-dev built it with its tests in
the change that carries this paragraph. What that leaves: the
mechanism is pinned at the driver and the scope, and no run over a
public path has repeated the row with the fix, so the positive control
the record says its AutoNAT reading lacks is still not run. The
record's own text stands as the dated account it is.

### Implement in this order

**Steps 1 and 2 are SPIKE-004's, and they come before any behaviour is
enabled.** The list below used to begin at what is now step 3, and
following it would have enabled a dialling behaviour while every
unticketed dial was still classified `KademliaQuery` — refused, as a
data-plane origin, against the infrastructure the stage exists to use.

**Five obligations sit on this stage without being numbered steps
below.** They are recorded here because the features-on change is the
moment each became visible, and a manifest comment — or a test comment —
is not where a stage's obligations belong. Two of them (`dns`, and the
spike-lock drift) predate Stage 11; they are named here because nothing
else names them.

- **`mdns` — MET 2026-09-27: the unlock taken, the mechanism built
  (2026-09-20), the multicast tests run in SPIKE-010's domains against
  the built mechanism at af489d38, every row PASS — the record, in
  order, below.**
  Read this bullet in order: the text through "that premise is now
  false in this repository's own record" is the record as it stood at
  the stage's close on 2026-09-19, with two later insertions marked in
  place — "**The bump has since been taken**" and "`dns` has since
  been built", both 2026-09-20 — which belong to the later layer and
  not to the 2026-09-19 record; the two paragraphs
  after it, dated 2026-09-20, are what moved — the mechanism is built
  and gated off, the environment is SPIKE-010, and the deadline read
  TAKEN-NOT-MET until that spike's node rows ran; the 2026-09-25
  paragraph adds one more condition of MET (the crate's unbounded
  stores, ADR-0053), and the 2026-09-27 paragraph closes it — the rows
  ran, MET.
  `contracts/DISCOVERY-CONFORMANCE.md`'s 2026-08-30 amendment defers the
  mDNS multicast tests to Stage 11 by name, "because that is where the
  libp2p feature set is next revisited under SPIKE-004, and where the
  dependency graph is re-resolved anyway", and states that this is a
  deadline rather than a preference. The revisit has now happened, in
  two parts. The feature could not be enabled on the graph pinned at
  the time: RUSTSEC-2026-0118 and -0119 were unresolved inside the
  `libp2p-mdns 0.48` line `libp2p 0.56` selects, so §8's dependency gate
  refused it. **But the advisories were not unresolvable, and that was
  measured at this stage's close** (2026-09-19; the Stage 9 record above carries
  the measurement and its cost): `libp2p 0.57` selects `libp2p-mdns
  0.49` on `hickory-proto ^0.26`, whose resolved `0.26.3` is past both,
  and `dns` clears with it. **The bump has since been taken**, so the
  pinned graph carries `hickory-proto 0.26.3` and the advisory gate is
  clean: what stands between `mdns` and its multicast tests is no
  longer an upstream fix nor a dependency decision, but the multicast
  MECHANISM Stage 9 never built; `dns` has since been built (its own
  bullet below, 2026-09-20). **The deadline is
  still UNMET on those terms**, and the stage cannot
  quietly inherit Stage 9's deferral a second time. The three options it had: take the
  bump before this stage closes (a PR of its own — the Stage 9 record
  costs it: re-vendoring `libp2p-autonat` at 0.16 with ADR-0051's
  patch re-applied, the transport crate's compile fallout, a yanked
  `chacha20` in the new graph, and every crate fact the Stage 11
  records pin by version re-measured) — TAKEN; close without it by re-deferring
  the tests explicitly, with an amendment naming the bump as the
  unlock and the stage that will take it, the way Stage 9 did; or
  close without it and leave the deadline recorded as unmet, which is
  the option the amendment exists to avoid. **What is no longer
  available is re-deferring on the premise that there is nothing to
  wait for** — that premise is now false in this repository's own
  record.
  **Decision taken 2026-09-20, by the owner: the multicast MECHANISM
  is built, in this stage, by p2p-network-dev.** The deadline reads
  TAKEN-NOT-MET until `DISCOVERY-CONFORMANCE.md`'s multicast tests run
  against the built mechanism, and MET when they do. One rule travels
  with the build, because the library it wraps forces the question:
  `libp2p-mdns 0.49` pushes `NewExternalAddrOfPeer` for every
  discovered pair with no trust check, so a discovery provider that
  let it through would write the Swarm's address book from a LAN
  broadcast. ADR-0011 (A 2026-09-20) says a discovery provider never
  does that: the emission is swallowed at the wrapper — and so, since
  2026-09-25, is the crate's answer to the Swarm's pending-dial hook,
  the second door a wrapped behaviour has (f85dd27) — and the only path
  from a multicast packet to a dialable address is the provider's
  normalization, bounds and dedup into `DiscoveryManager`, then
  `ConnectionManager` admission. That rule binds the next provider too.
  **One more condition of MET (2026-09-25):** three structures in the
  crate are unbounded and one is announcer-TTL'd — the record store and
  two per-interface buffers, one of them a query-amplification path
  (`DISCOVERY-CONFORMANCE.md`, Decision 2026-09-25 and its widening);
  they reach no dial and no book since f85dd27, so the exception stands
  with a flood measurement, and the deadline reads MET only once
  ADR-0053's rule 9 is met: the crate vendored and capped under
  ADR-0051's route, the announcer's TTL clamped, RFC 6762's
  once-per-second reply rule, the interface-failure event, and the
  flood harness asserting all of it — the work the owner ordered
  started on 2026-09-25, p2p-network-dev's.
  **The tests need a multicast domain, and the host offers none it
  controls** — `lo` carries no `MULTICAST` flag, and the shared
  interface's behaviour would be inherited rather than chosen — so
  **SPIKE-010** (`SPIKES.md`; opened 2026-09-20, release-gate regime,
  harness under `spikes/spike-010/`, built by p2p-network-dev) is the
  environment: a carrying domain and a blocking domain, each measured
  before any node runs, the shape phase B gave the NAT rows. MET is read
  off that spike's recorded run, never off a green result on a network
  nobody measured.
  **MET 2026-09-27.** The spike's node rows ran: `spikes/spike-010/REPRODUCTION-2026-09-27.log`
  (a1b37dd2, #131) records six rows in one pass against af489d38 —
  environment, discover (guarantees 12 and 13, both doors read at the
  root funnel; the mutation that proves each door is the spike
  README's, off the log), path-blocked (silent, not
  degraded), host-blocked (`MdnsInterfaceFailed` → Degraded, static
  Healthy), crafted (ADR-0052's refusal at the learn site), interface
  change — all PASS. With rules 2–5 and 10 of ADR-0053 on `main` and
  `mdns_bounds.rs` green in CI, its rule 9's conditions of MET hold; the
  verdict and its named limits (IPv6, a real LAN, real hardware) are
  `SPIKES.md` SPIKE-010's. Owed after it, p2p-network-dev's: every
  row promoted into `tests/discovery-conformance` as permanent
  tests that say "not run: no multicast domain" where the domain is
  absent, and the CI job that builds the domain.
- **`dns` — BUILT 2026-09-20, by p2p-network-dev, as Stage 11's fifth
  obligation** (the Swarm builder wraps the base transport in the DNS
  transport; the `/dns4` refusal lifted with it; the dial test the §15
  precondition named exists — `crates/transport/libp2p/tests/dns_transport.rs`;
  `discovery/providers/static-bootstrap.md` §DNS ownership records what
  the build does now, including the one deployment-visible change: a
  host with no resolver configuration starts on an empty resolver and
  reports `ResolverUnavailable` once — 816e477; as first built it
  refused to start). The record of the gap it closed, as it stood
  until that day:
  `discovery/providers/static-bootstrap.md` says DNS resolution happens
  when the dial path consumes the multiaddress, and `profile-config`
  accepted `/dns4` and `/dns6` accordingly until 2026-09-19, when it
  began refusing them in a build without `dns` (`AddressHostNotBuilt`;
  §15's precondition). The `dns` feature is not
  enabled and the Swarm's transport is TCP alone (plus the relay client's
  when one is configured), so such a dial fails
  `MultiaddrNotSupported` — which `attempt_is_structural` classifies as
  structural, so `record_permanent_failure` runs and
  `known.remove(ticket.address())` drops the address from the book.
  **Say what that does and does not mean today.** `known` is the address
  BOOK, written only by `learn_address` — from a successful establish,
  from Identify, or from the operator's `AddAddress` command (this
  record first named a `LearnAddress` command that never existed;
  corrected 2026-09-25) — so what is
  forgotten now is an Identify-learned or explicitly-learned `/dns4`
  address, dialled once and removed. No configured bootstrap address
  reaches it at all: nothing composes a static-bootstrap provider,
  `DiscoveryManager` never dials, and provider composition is Stage 12.
  So the live defect is the book eviction; the sharper consequence —
  a configured DNS bootstrap peer discarded on first use — arrives with
  Stage 12 unless this is fixed first, which §15 now makes a
  precondition of composing any profile that names a DNS host. Either way it contradicts
  `static-bootstrap.md`, which says the ConnectionManager applies its
  normal bounded retry and backoff. This predates Stage 11 and is named
  here because nothing else names it. **Owner assigned 2026-09-20
  (architect-cto, on the owner's instruction to settle it):** `dns` is
  a transport construction and belongs to p2p-network-dev, as one
  of this stage's five obligations, sequenced AFTER the mDNS mechanism above
  and BEFORE Stage 12 composes any profile that names a `dns4`/`dns6`
  host — §15's precondition is what it discharges. Building it meant:
  the DNS transport constructed in the Swarm (the feature flag alone
  is nothing, per `static-bootstrap.md` §DNS ownership), the
  `AddressHostNotBuilt` refusal lifted for a build that has it, and the
  book-eviction defect above closed so a resolution failure is a
  retried dial failure and not a forgotten address. **All three are
  done (2026-09-20):** `.with_dns()` follows `with_tcp` in the builder;
  a `/dns4` dial no longer yields `MultiaddrNotSupported`, and the
  structural classifier was rewritten to ask the address rather than
  the error's variant (c060ce8, 8c11772), since the DNS wrap re-shapes
  every dial's error; `DIALABLE_HOST_PROTOCOLS` carries `dns4`/`dns6` and the
  variant is dormant with no constructible input. Not measured: a
  successful resolution end to end — nothing composes the provider
  before Stage 12.

- **The connectivity behaviours ship GATED OFF, and `ClassGated<B>`
  lands before the first commit that reaches ANY of the three routes to
  a retained infrastructure-only connection** — a wrapped behaviour
  announcing a reachability origin, an `attempt_dial` call site passing
  one, or a relaxation of the inbound arm (§14 enumerates them).
  Owner's ruling, 2026-09-07, taken
  when phase 1b's config half was about to model
  `transport.connectivity` — whose schema makes `relay.client.enabled` a
  `literal[true]`, so modelling it is what would otherwise construct a
  relay client by default. Recorded here rather than only in the instruction file (today the
  `libp2p-connectivity` skill states it beside this record)
  because this is where the construction order lives: a decision about
  ordering stated only in the operating contract is the shape Stage 10's
  exit gate had, where a shipping decision sat somewhere that could not
  enforce it. The restriction itself is §14's protocol-isolation
  invariant below; the commit it must precede is **step 3's**, not step
  5's, because step 3 reaches routes 2 and 3 at once — it dials a static
  AutoNAT server under `AutonatProbe` (route 2, an `attempt_dial` call
  site of ours) and must relax the inbound arm to serve a dial-back
  (route 3). **Route 1, not 2, is what this said until 2026-09-09, when
  the pinned crate was read rather than assumed**: the AutoNAT v2 client
  emits only `ExternalAddrConfirmed`, `GenerateEvent` and
  `NotifyHandler`, so it never dials and there is no behaviour-originated
  dial to classify; the dial-back is the SERVER's, and belongs to step 4
  — which reached route 1 with it on 2026-09-18.
  A guard written as a grep over `attempt_dial` call sites would see
  route 3 but not route 2 — and route 2 is exactly what a grep does see,
  which is the reverse of what this paragraph used to claim.

- **An accepted document describes an infrastructure-only state this
  build cannot hold, and step 3 owes the decision.**
  `transport/libp2p/CONNECTIVITY.md`'s protocol matrix gives Identify and
  bounded ping a `yes` in the infrastructure-only column, and ADR-0036
  opens a clause "on an established infrastructure-only connection:".
  Today no such connection survives long enough for either: the inbound
  arm closes it in the same loop iteration as `ConnectionEstablished`.
  That is MEASURED, not asserted — deliberately, since asserting it would
  resolve this very conflict in code, which is what this bullet exists to
  avoid. What `tests/connectivity/tests/advertised_protocol_set.rs`
  asserts is only that such a peer is established and then closed.
  Step 3 has to relax that arm anyway for the AutoNAT dial-back, so it is
  the step that must decide whether the documents or the code move
  (AGENTS.md §2 — the conflict is named here rather than resolved in
  prose). **DECIDED with step 3's adapter (2026-09-17): the code moved
  to the documents.** A retained infrastructure-only connection now
  exists — an AutoNAT server's inbound, kept under `AutonatProbe` while
  this profile holds an outbound to it — and it carries exactly what the
  matrix grants that class: Identify and the client's dial-back
  protocol, measured by `tests/connectivity/tests/autonat_client.rs`
  as an exact set. Bounded ping was not constructed before Stage 11,
  so the matrix's `yes` for it was then a target, not a claim; #129
  builds it (`relay_keepalive.rs`, the `ping` feature).

- **Committed spike locks drift silently when the root manifest
  changes, and nothing checks them.** A spike harness is its own
  workspace but path-depends on production crates — and
  `crates/transport/libp2p` declares `libp2p = { workspace = true }`,
  which resolves against the ROOT manifest wherever that crate is built,
  including from inside another workspace. (Not feature unification,
  which does not cross a workspace boundary; getting the mechanism right
  matters for the check below, which must re-resolve each spike rather
  than inspect a unified feature set.) Its committed `Cargo.lock` then
  names fewer packages than the build needs. `cargo metadata --locked` fails;
  a plain `cargo run` rewrites the lock instead, silently, destroying the
  pinning the README claims. SPIKE-003's and SPIKE-004's READMEs now
  document `cargo run --locked`, and SPIKE-002's does since this change;
  SPIKE-006 commits no lock, so `--locked` would fail there and it names
  the plain form correctly. Stage 11's
  features-on change did exactly this to SPIKE-003 — though **that lock
  was already broken before it**, missing the
  `interweave-kademlia-control-api` package since Stage 10 plus three
  dependency edges on `interweave-transport-libp2p`
  (`interweave-discovery-api`, `interweave-kademlia-control-api`,
  `sha2`), so the features-on change
  added a third reason rather than the first. It was found in review
  rather than by any check. **SPIKE-002's harness is in that state too**,
  needing `interweave-discovery-api`, for a reason unrelated to Stage 11
  — it path-depends on no crate that reaches libp2p. Both were stale for
  pre-Stage-11 reasons; only one is also stale for a Stage 11 reason. The durable fix is a tree
  check asserting `--locked` resolves for every committed spike lock,
  wired into CI like any other guard; writing
  it means fixing SPIKE-002's lock in the same change so the guard can
  be green when it lands.
  **DONE 2026-09-19** (`tools/checks/check_spike_locks.sh`, wired into
  CI and `cargo xtask`, with a self-test whose positive case is a lock
  the manifest has outgrown). Two things the guard measured that this
  paragraph had wrong, and they are worth keeping because both are the
  same mistake — a count taken once and then trusted. **All THREE
  committed locks were stale, not two**: SPIKE-004's was too, and no
  review had named it. And what each was missing was SMALLER than
  recorded — SPIKE-002 the `interweave-discovery-api` package and two
  edges (`bs58` and `interweave-discovery-api`, and no `either` edge at
  all: its harness path-depends on nothing that reaches
  `interweave-transport-libp2p`), SPIKE-003 and SPIKE-004 a single
  `either` edge each; the
  `interweave-kademlia-control-api` package and the three edges this
  paragraph names had been resolved by intervening work. The locks were
  therefore updated MINIMALLY (a plain resolve, not
  `cargo generate-lockfile`, which rewrites from scratch and moved
  eighty-odd packages onto newer patch versions when tried): twelve
  inserted lines across the three, nothing removed, no pinned version
  moved — so each spike's evidence still corresponds to the versions it
  was measured at, which is the whole reason a spike commits a lock.

**Between step 2 and step 3 sits a change with no number: `autonat`,
`relay` and `dcutr` entered the libp2p feature list.** It is unnumbered
because it constructs nothing and therefore proves nothing — no field, no
constructor, and at the time no configuration either — so it is not a step
anyone can be at. The configuration half is spent: the paragraph below is
the change that supplied it. It
is recorded here because the steps below were written when those features
were absent, and several of them cited that absence as the reason a rule
could not be violated. Those reasons are spent: from here the guarantee
is the outbound gate, the trust classification and their tests.

**A second unnumbered change sits beside it: the profile document now has
a `transport.connectivity` block.** Unnumbered for the same reason — it
constructs nothing. `profile-config` models the whole section the schema
defines, enforces every range, the cross-field rules (seven at the time; an eighth, the AutoNAT client's refresh interval below its evidence lifetime, joined with step 3's adapter) and the two
pinned-literal classes, and refuses a static relay or AutoNAT server
whose PeerId is in neither `trust.allowed_peers` nor
`transport.connectivity.infrastructure.allowed_peers`. **That last rule
is why the block landed before anything reads it**: SPIKE-004 measured
that a gate refusal of a behaviour-originated dial surfaces as nothing at
all, so an unauthorized configured relay would be a relay that never
connects with no diagnostic anywhere, and the only legible place to
refuse it is configuration.

It also supplies the **first production constructor of an
`InfrastructureSet`** — ADR-0036's second class had been expressible in
code since Stage 5 and in a profile document never, until this block —
by making the `infrastructure` field that type rather than a parallel
one, so the ceiling and the bounded-sequence guard are not duplicated. A profile
that says nothing about transport gets standard v1's client roles
configured, both server roles off, and an empty infrastructure set. What
it does NOT do is build a behaviour: the owner's 2026-09-07 ruling stands
and nothing constructs an AutoNAT client, a relay client or DCUtR from
this block.

1. **dial attribution**: every behaviour-originated dial reaches the
   root gate under its own `DialOrigin`, and the map that carries it
   drops a note for a dial the Swarm refuses before the pending hook;
   the COMMAND PATH sets `RelayCircuit`, since the transport rather
   than the behaviour dials a circuit: `attempt_dial` builds the
   `DialRequest` carrying the origin and admission runs there, and
   `AdmittedDial::from_ticket` — called by `attempt_dial` immediately
   after admission, before the Swarm is touched — enforces the
   address/origin PAIRING both ways. **The attribution and the pairing
   enforcement landed in PR #71**; no caller supplies `RelayCircuit`
   yet, and the reason is the command path rather than any behaviour —
   a circuit is dialled by the transport, so no behaviour supplies this
   origin by design; what is absent is a call site, and the relay
   transport the builder never installs — every
   `attempt_dial` call site today passes `Manual` (`runtime/commands.rs`)
   or comes from the retry tick. The mechanism is there and its first
   user is step 5. **The `relay` FEATURE no longer arrives with step 5**:
   it was compiled ahead of the ordered list below, together with
   `autonat` and `dcutr`, in a features-on change that constructs
   nothing. What step 5 brings is the constructor.
   **One label decides whether relaying works at all**, and step 2's
   move of `RelayCircuit` into `names_application_destination` is what
   armed it: `relay::client::Behaviour` emits two dials of its own
   (`libp2p-relay 0.21.1` `priv_client.rs:334` and `:373`) — a
   reservation, and the dial that establishes the relay connection a
   circuit request needs — and BOTH name the relay rather than the
   destination — read from the two call sites, and pinned from the other
   side by R5.11, which requires that no behaviour-made dial targeted
   the destination (R5.10 prints the targets and is a note, so it cannot
   fail). Both are exchanges *with* the relay and must carry a
   reachability origin. Label the second `RelayCircuit` and, now that
   the origin names an application destination, every circuit through an
   infrastructure-only relay is refused at its set-up dial — relaying
   broken for exactly the peers it exists to reach.
   **The gate records its own refusals here**: the Swarm discards the
   denial of a behaviour dial, so a refusal that is not written down
   at the hook is written down nowhere;
2. **resolve D1, D2 and D3 — DONE: D1 and D2 on 2026-09-04, D3 on
   2026-09-05.** `DcutrHolePunch` was admitted for a
   `ConnectivityInfrastructureOnly` peer, which
   `transport/libp2p/CONNECTIVITY.md` §4's matrix forbids unqualified
   ("DCUtR as destination peer | no"); `RelayCircuit` was admitted for
   that same destination, which §4 now forbids by a row of its own; and
   `PreAuthAdmission` bucketed a relayed inbound by the source PeerId
   the circuit carries, which `contracts/CONNECTIVITY.md` §10 forbids by
   name. All three were code fixes. **D2 was a document conflict
   first**: §4's matrix had no row for a circuit whose DESTINATION is
   the infrastructure-only peer, and §11 excluded only
   `direct-user-command` and `kademlia-query`, so an accepted document
   arguably permitted the behaviour. ADR-0036's Amendment 2026-09-03
   added the row and both sections inherited it (AGENTS.md §2), which
   left D2 a code change — and it separated the two relay origins rather
   than moving both, because `RelayReservation` must stay outside the
   predicate or every relay the stack needs is refused. D1 and D2 moved
   `DcutrHolePunch` and `RelayCircuit` into
   `names_application_destination` (renamed from `is_data_plane` in the
   same commit); D3 charges a relayed inbound to the relay rather than
   to the source PeerId the circuit asserts. All three landed before
   DCUtR or relayed paths are built, not after, and the spike harness
   reports zero divergences.

   **Two design items sat under this step, and step 2 settled both.**
   The first was the exit-gate test's shape.
   `tests/transport-contract/tests/stage2_exit_gate.rs` carried a test
   called `an_infrastructure_peer_cannot_reach_the_data_plane_by_any_origin`,
   and it derived both of its loops from the predicate under test — so
   it passed for ANY definition of that predicate and could not catch
   the misclassification the name it then carried claimed. **Fixed
   2026-09-03**: it asserts an explicit origin/outcome table with a
   length check against `DialOrigin::ALL`, and is now called
   `an_infrastructure_peer_reaches_the_data_plane_only_where_this_table_says`,
   which is what a table-driven test can honestly claim. Two rows were
   pinned wrong on purpose — the D1 and D2 admissions — so the table
   was one of the places step 2 had to change, and **on 2026-09-04 step
   2 flipped both to `false`**.

   The second was **the predicate's NAME being the defect's root**:
   `is_data_plane` described traffic, while the rule it decides is
   ADR-0036's WITH/FOR question — does this origin name the peer as an
   application DESTINATION. SPIKE-004 misread it in precisely that gap,
   twice. **Renamed to `names_application_destination` on 2026-09-04**,
   in the same commit that moved `RelayCircuit` and `DcutrHolePunch`
   into it. `KademliaQuery` stays in the set although routing is not
   application data, and **that was always an observation about the
   NAME rather than a reason to move the origin**: it stays refused for
   an infrastructure-only peer whatever the predicate is called —
   ADR-0036's matrix row, `CONNECTIVITY.md` §4 and §11 and the digest
   all say so, and letting it out would widen the infrastructure set,
   which is the exact failure ADR-0036 exists to prevent. The rename
   changed what the code SAYS and moved no origin on its own; the two
   origins that moved did so on the matrix's authority, not the name's.

   **A third item was raised here and DISPROVED; it is recorded so it
   is not raised again.** The concern was that the reconnect scheduler
   re-dials an infrastructure-only peer under a refused origin
   forever — `learn_address` admits such a peer's addresses to the
   book, `record_failure` schedules a retry with no class filter, and
   the tick dials under `DialOrigin::ConnectionManager`, which `admit`
   refuses `NotAuthorizedForDataPlane`. The first three are true and
   the conclusion does not follow. `refusal_settles_the_peer` counts
   `NotAuthorizedForDataPlane`, so `retry_claim` returns `Cleared` and
   `clear_retry_claim` REMOVES the retry entry outright rather than
   rescheduling it; `authorization_failures_clear_the_claim` pins that,
   and its own note says why — "re-offering it every tick is a busy
   loop against a decision that will not change on its own". So the
   gate enforces `CONNECTIVITY.md` §11's rule and the scheduler does
   not fight it. What remains is one refused dial and one diagnostic
   per underlying failure, after which the peer leaves the retry table.
   **That is not a divergence and needs no fix**; whether the scheduler
   should skip offering a non-`DataPlaneTrusted` peer even once is a
   cheap tidy-up, not stage work;
3. AutoNAT v2 client — **two of `AUTONAT.md` §4's three client bounds
   had no mechanism in the pinned crate, and ADR-0051's bounds table is
   where that is recorded.** `max_candidate_addresses_per_cycle` maps to
   `Config::with_max_candidates`, whose default is 10 against a
   configured 4, so it must be set rather than inherited. The in-flight
   ceiling is hard-coded at ten per connection with no field and no
   setter, and it is the CRATE'S: `docs/architecture/resource-limits.md`
   now says so, and the `ReachabilityManager` holds no in-flight
   accounting — an earlier version of this paragraph made it the
   manager's "to hold by how many addresses it re-tests", which was the
   probe-planning half PR #84 removed. The per-request timeout is
   hard-coded at 10s against the 15s once configured — stricter, so no
   bound broke, but the configured number described nothing.
   **`max_inflight_probes` and `timeout` were therefore owed a removal
   from `AutonatClientConfig`, `config.schema.yaml` and
   `examples/connectivity-infrastructure.yaml`, and this step's first
   PR (#84) removed them**, together with the four restatements across
   three documents that presented them as defaults — §4's two client
   rows, `CONNECTIVITY.md` §22's and `resource-limits.md`'s client row.
   FOUR SERVER LOOK-ALIKES had to survive, across four documents and
   the code — `AUTONAT.md` §7, `CONNECTIVITY.md` §6, the schema and the
   example profile — and only the code one was mechanically held. Step 4 then removed
   all four (#93): the server's `timeout` named nothing — the pinned
   server bounds request and dial-back at 10 s in code (`AUTONAT.md`
   §7's note) — so `AutonatServerConfig::timeout_ms` is gone and
   `check_ranges`' fixed-length row table reads 24 rows (28 before step
   3, 25 after it), its test mirror the same. The other three were not
   held. The schema and example keys were
   the sharpest — byte-identical to the client's lines above them in
   both files, and the field's serde default means deleting both leaves
   every check green; `shipped_examples.rs` catches only the reverse
   loss. `AUTONAT.md` §7's and `CONNECTIVITY.md` §6's rows are prose.
   Disambiguate by the struct, the section, or the
   `autonat.client`/`autonat.server` block, never by the string. Two
   earlier versions of this said the code was the unguarded one and then
   that the schema was the guarded one; both were backwards. Leaving THE
   CLIENT KEYS would have been the "config the schema documents but
   nothing read" defect this repository has already shipped once.
   **What the step's second PR built and proved (2026-09-17), and what
   it did not.** `ReachabilityManager` has its adapter:
   `SubstrateConfig.autonat_client` (default `None`, the 2026-09-07
   ruling) builds `Toggle<ScopedCandidates<client::Behaviour>>` with
   `with_max_candidates` only; `autonat_driver` folds outcomes into the
   manager, counts refusals under §9, schedules `retest` (refresh,
   second observer, retry under the gate's backoff), dials static
   servers under `AutonatProbe` (route 2), offers a server only when
   this profile dialled it and its Identify carries the protocol, and
   advertises and withdraws external addresses from the verdict alone;
   `dialing.rs`'s inbound arm retains a known server's inbound under
   `AutonatProbe` (route 3). PROVED over real sockets
   (`tests/connectivity/tests/autonat_client.rs`): route 2 admitted and
   announced with nobody asking; route 3's retained inbound offered
   exactly Identify and the dial-back protocol; an infrastructure-only
   bystander still established-then-closed. PROVED over a real Swarm
   with a constructible outcome (`autonat_driver.rs`): two distinct
   servers verify and the address is advertised, a lapse withdraws it,
   a stranger's report is refused by name. NOT PROVED, and not provable
   on loopback since §6 refuses the candidate: a real probe and a real
   dial-back THROUGH THE SUBSTRATE, and so `verified_public` from the
   wire — SPIKE-004 phase B's, with the rest of that matrix. **"Constructible" was the gap
   (2026-09-18):** the only outcome a test could construct was a
   success, and the failure classifier matched an error text the
   crate's public event never carries, so every real failure was "no
   outcome" and no failure vote was ever recorded. Found by the first
   outcome produced over the wire, in step 4's harness; fixed with a
   crate-level two-Swarm test (`tests/autonat_outcome_wire.rs`) that
   feeds the classifier a failure a real server made — which is also
   ADR-0051 Decision 3's owed test, at crate level. Route 3 is keyed on "is a server"
   (the owner, 2026-09-17), not on a probe window; a network change is
   seen only as a change of the bound listener set — the adapter's own
   comparison until step 10 made it the runtime's — and an OS network
   monitor is Phase 7's to bind;
4. AutoNAT v2 server role — including `AUTONAT.md` §7's dial-back
   restriction, which the crate does not implement, at the PENDING hook
   because the established one runs after the target is contacted. The
   crate-level half of ADR-0051 Decision 3's owed two-Swarm test is
   already written (`crates/transport/libp2p/tests/autonat_outcome_wire.rs`,
   PR #90): this step cites it and does not re-own it; the
   substrate-level half stays SPIKE-004 phase B's.
   **What the step built and proved (2026-09-18), and what it did
   not.** `SubstrateConfig.autonat_server` (default `None`, the
   2026-09-07 ruling) builds the vendored server under three wrappers:
   `ProbeServer` — §7's target rule (literal IP, equal to the observed
   source of the request's own connection, the same address-class rule
   as the client's candidates) at its pending hook, and the three
   budgets at the request's dial command, before the crate issues the
   dial (not before it parses the request: a flood's request cost is
   the crate's per-connection cap's to bound, and §7 says so); `Attributing`
   with `always(AutonatProbe)`, so the dial-back is the
   `libp2p-connectivity` skill's route 1, reached for the first time; `ClassGated` for the
   infrastructure service, so the dial-request protocol is offered to
   both authorized classes and to nobody else. With the server on, the
   inbound arm retains every authorized inbound under `AutonatProbe`
   (route 3 widened). The field sits after the gates like every
   dialling behaviour, because a later pending-hook denial no longer
   strands the gate's ticket (PR #91, found designing this step).
   PROVED over real sockets (`tests/connectivity/tests/
   autonat_server.rs`): an infrastructure-only client's inbound
   retained and offered exactly Identify and the dial-request protocol;
   its loopback target refused by name before any socket, the client
   hearing a probe failure, no connection reaching it, and the gate
   counting the refused dial-back as a release; a peer in no trust set
   established-then-closed; the same client closed at establishment
   with the server off. PROVED at crate level
   (`tests/autonat_server_wire.rs`, against `autonat_outcome_wire.rs`
   as the control that a dial-back is seen when made): a target refusal
   and a budget refusal reach the client as two classes, and a refused
   request is never also reported as served — the crate's own report
   says how the exchange went, not the dial, and read raw it called a
   refused dial-back served. NOT PROVED, and not provable on loopback:
   a dial-back MADE through the substrate, since §7 refuses every
   loopback target — SPIKE-004 phase B's, with the source-equality and
   unrelated-public-IP cases that need a second interface (R4.12's
   scoping). Two things the step found and recorded: the profile's
   server `timeout` reached no mechanism and was removed (§7's note);
   and the rate windows bound nothing before the driver's first tick
   until the pruning was fixed. Design questions parked for step 5+:
   the release counter in `DialRefusals` is global and wants keying by
   origin once relay reservations also reach `take_placeholder`; and a
   retained client inbound lives to the idle timeout after its probe,
   which §7's budgets do not count;
5. Circuit Relay v2 client reservations — **in two halves, like step
   3.** The first (2026-09-18) is the policy: `ReservationManager` in
   `crates/transport/runtime`, pure and enumerable — targets from the
   direct-inbound verdict capped by the maximum and the population,
   static before learned, a per-relay ladder with the attempt count
   carried through a re-ask, addresses advertised only while active,
   a stranger's or an unasked report refused by name, every list
   bounded (`RELAY.md` §4's note of 2026-09-18). The second (2026-09-18,
   the same day) is the libp2p adapter, `runtime/relay_driver.rs`: the
   relay client TRANSPORT composed into the Swarm's stack by
   `with_relay_client` only when `SubstrateConfig.relay_client` is
   `Some` (the builder branches on the switch, so a default profile
   composes no relay transport), the client behaviour under
   `Attributing` with `always(RelayReservation)` (the reservation's
   control dial is a behaviour dial — SPIKE-004 R2/R6, route 1) and
   under `ClassGated` for the infrastructure service (the stop
   protocol offered to the two authorized classes only), the crate's
   own `ExternalAddrConfirmed` swallowed by `ReservationScope` so the
   Swarm advertises the manager's set; the driver listens on
   `<relay>/p2p/<id>/p2p-circuit` per `Action::Reserve`, rotating a
   relay's addresses across asks, folds every `NewListenAddr` into
   `record_accepted` and every `ListenerClosed` into `record_failed`
   except the close of a listener it removed itself, follows the
   AutoNAT verdict in the same turn it is produced, learns relays from
   Identify under the opt-in, and forgets a learned relay on the trust
   change that de-authorized it. **What the wire test proved**
   (`tests/connectivity/tests/relay_client.rs`, against a bare relay
   server with an external address — SPIKE-004's note 10): the static
   relay dialled under `RelayReservation` and admitted toward an
   infrastructure-only peer; the address the relay reported advertised,
   and the relay itself recording the acceptance on the one connection
   the subject dialled, offered Identify and the stop protocol and
   nothing else; a static relay in no trust set refused by the gate
   under the same origin and never reaching a socket, the manager
   recording the failed ask and one-of-two held reported `Partial`; the
   loss of the relay's connection withdrawing the address within a
   second of the close (R10.10's bound) and the relay asked and
   accepted again after its backoff; under the opt-in, a trusted peer
   advertising the hop protocol learned and reserved on over its
   existing connection — the relay sees one connection, not two — and
   forgotten with its address on de-authorization, a trusted peer
   without the protocol never a relay. **What it did not prove**: a
   circuit through the reservation (step 7); a renewal (the crate's
   default lifetime is an hour); a relay with several external
   addresses (loopback binds one), so the bounded list is proved by
   the manager's tests alone; and the reservation target following a
   REAL verdict, since no AutoNAT client runs in the test — the
   verdict feed is exercised by the manager's tests and read, not
   measured, in the runtime. **Two things the round-1 review of PR #96
   found and the adapter now handles**: an ask that nothing answers —
   a relay de-authorized between its dial and its establishment is
   denied and hidden by `ClassGated`, and the client never closes the
   listener — ends at `REQUEST_HORIZON_MS` (a handshake plus the
   crate's reserve timeout) or at the trust change itself; and every
   event of a listener the driver removed is the driver's until its
   close, so a relay's second address queued behind a release never
   reaches the consumer as an ordinary listener. **One thing left open
   for step 7 and settled there**: the client's ask extends its
   addresses through the other behaviours, so a `/p2p-circuit`
   address of the relay held by Identify's cache or the Kademlia table
   would be dialled through the relay transport under
   `RelayReservation` — and a relayed connection to the relay retained
   under that origin is the row ADR-0036's amendment forbids for
   `RelayCircuit`. Step 7 settled it at the ESTABLISHED hook rather
   than the pending one: the path decides the origin the retention is
   asked under, so such a connection is refused when it comes up,
   whatever address list produced it (the driver's
   `a_relayed_outbound_is_judged_under_relay_circuit_whatever_dialled_it`;
   no two-relay wire test, since the pinned crate's address extension
   is not reproducible on demand). And a `Release` frees the relay's
   reservation at the connection's idle timeout: the pinned 0.22.0
   client resets its reservation and stops keeping the connection
   alive, and the relay drops the slot when the connection closes
   (RELAY.md §5's 2026-09-25 note; 0.21.1 held it until the next
   renewal);
6. Relay server role — **`relay::Config::default()` is not `RELAY.md`
   §8**, in both directions (128 KiB and 120s per circuit against 64 MiB
   and 1h; reservation ceilings looser than §8's), `max_pending_control`
   has no field in the struct, and every per-peer ceiling admits one
   more than it says because the crate refuses on `>` rather than `>=`.
   **Built 2026-09-18** (`runtime/relay_server_driver.rs`): the crate's
   server under `ClassGated` for the infrastructure service (§8's
   service admission is the class gate: the hop protocol is offered to
   the two authorized classes and to nobody else), not `Attributing`
   (it dials nothing); every ceiling set from the profile, the per-peer
   ones handed over one below; `max_pending_control` removed from the
   profile block as the AutoNAT server's `timeout` was, since nothing
   honours it (RELAY.md §8's note names what bounds control work
   instead); the inbound arm retains every authorized inbound under
   `RelayReservation` when the server is on, the closure naming the
   origin; every crate event translated to `RelayServed`. **What the
   wire test proved** (`tests/connectivity/tests/relay_server.rs` at step 6;
   since Stage 11, #129, the exact ceilings and the gate's filter are proved
   at the crate surface by `crates/transport/libp2p/tests/relay_hop_gate.rs`,
   where the stranger is offered nothing rather than closed, and the
   circuit event naming both ends and the `RelayServed` acceptance below
   are no longer observed by any loopback test — `relay_server.rs` says so
   at #129): an
   infrastructure-only requester's reservation dial retained and
   offered Identify and the hop protocol and nothing else, its
   reservation accepted; the per-peer ceiling EXACT — the same PeerId
   on a second connection denied `ResourceLimitExceeded`, which the
   crate's own comparison admits, so the one-below hand-over is proved
   on the wire — and the global ceiling exact; a stranger closed at
   establishment and served nothing; a circuit request answered at
   the relay as a circuit event naming both ends. **What it did not
   prove**: a USABLE reservation and a circuit carrying bytes — a
   reservation's addresses are this profile's verified external
   addresses, which loopback cannot produce (§6 refuses a loopback
   candidate), so each client's listener closed with
   `NoAddressesInReservation` after the acceptance and the circuit
   failed at its far end; SPIKE-004 phase B is where a reservation
   carries an address, and step 7 is where a circuit is a path;
7. relayed inbound/outbound peer paths — **built 2026-09-18**, in the
   runtime rather than a new crate: a peer's path is read from the
   endpoint at establishment (`OpenConnection.path`), and the
   consumer's `Connected { peer, path }`, `PeerPathChanged` and
   `Disconnected` are derived per LOGICAL peer from the open set
   (`dialing::path_events`) rather than from the Swarm's
   per-connection events, which is `contracts/CONNECTIVITY.md` §5's
   "no second `PeerConnected`" — the Swarm reports a second
   `ConnectionEstablished` for a peer already connected, and the
   derivation is what absorbs it. A `/p2p-circuit` address is judged
   under `RelayCircuit` from every caller that dials it — `Dial`,
   `DialPeer` and the retry scheduler, through `dialing::origin_for`;
   the scheduler's half was PR #101 round 1's finding, a learned
   circuit route scrubbed by its own retry under the pairing check —
   and a connection that came up over a circuit,
   in either direction, is retained only for a data-plane far end
   (`retention_origin`; ADR-0036's amendment). The relay-derived
   address set is decided here too: the relay SERVER is told only
   the direct external addresses (`ServedAddresses`), so a dual-role
   profile hands its clients no circuit through a circuit — RELAY.md
   §8's step-6 note — measured on the wire in `relay_server.rs`
   against an upstream relay (still `relay_server.rs`'s dual-role test
   since Stage 11, #129, pinning that the derived address does not open
   the gate; the filter itself is proved at the crate surface by
   `relay_hop_gate.rs`). **What the wire test proved** (`tests/connectivity/tests/relayed_paths.rs`, two
   production runtimes across a bare relay with an external address):
   a circuit to an infrastructure-only far end refused at the gate
   before any socket — the relay never saw the dialer — and to a
   data-plane peer admitted, the relay accepting the circuit and each
   end announcing the other ONCE with `Relayed`; a direct v2 message
   accepted over the circuit and drained at the endpoint it named; a
   direct connection joining the relayed one reported at both ends as
   `PeerPathChanged { relayed -> direct, DirectEstablished }` and not
   a second `Connected`; and an infrastructure-only SOURCE over a
   circuit established, refused and closed at a destination serving
   probes and circuits — never announced — where the same source
   with data-plane trust is retained; and a circuit route the relay
   denies retried by the scheduler as a relay circuit that reaches the
   relay again, the route kept. **What it did not prove**: the
   downgrade when the last direct connection closes with a circuit
   remaining (nothing closes one connection of a pair on demand; the
   derivation's unit test carries `DirectLost`); that the origin is
   `RelayCircuit` and not `Manual`, which the gate cannot tell apart
   on the wire since both are application origins (the unit test
   pins it); §5's stability gate before a direct path counts as
   preferred — step 7 announces the change the moment the set
   changes, and the interval is step 9's, as is `reason: dcutr`
   (step 8 supplies the punch); a circuit's byte and duration limits
   at the relay (the bare relay's defaults, not `RELAY.md` §8's); and
   any NAT, every address being loopback. **Still open after step 7**,
   for the step that composes connection lifetime: whether an
   infrastructure-only relay's idle control connection should close
   before the Swarm's idle timeout — at the pinned 0.22.0 a `Release`
   already stops the keep-alive and the relay frees the slot when the
   connection closes (RELAY.md §5's 2026-09-25 note; #115's forced
   close was withdrawn because it would have cut a data-plane relay's
   application connection and live circuits) — which is a decision
   about the AutoNAT adapter's connection to the same peer too; and a
   relay AT its reservation ceiling sheds its clients' renewals
   (RELAY.md §8's note), which no wrapper can correct since the crate
   answers before a wrapper sees the request — a vendored patch under
   ADR-0051 is the shape of a fix, if one is wanted;
8. DCUtR — **the crate has no knobs**, so §13's four-concurrent,
   one-per-peer and five-minute cooldown must be built here. **They do
   not belong to the dial gate alone.** The gate sees independent dials
   and is handed no attempt outcome: the spike measured that one punch
   produces a dial at BOTH ends, so no single gate sees the attempt —
   only its own half — and the outcome reaches the DCUtR behaviour
   rather than the gate. So the ATTEMPT
   lifecycle is the DCUtR adapter's to track — open, candidates,
   outcome — and what reaches the gate is a token for that attempt,
   which the gate admits or refuses as a unit. (Candidate multiplicity
   is a further reason to expect the same, and is NOT measured: on
   loopback each endpoint dialled once.) **Built 2026-09-18**
   (`hole_punch.rs`, `runtime/dcutr_driver.rs`): the crate under
   `HolePunchScope`, under `Attributing` with `always(DcutrHolePunch)`
   and the DATA-PLANE class gate — so a non-data-plane peer is offered
   no DCUtR handler and no attempt begins toward it (§2, D1 at the
   handler beside the gate) — constructed only when
   `SubstrateConfig.dcutr` is `Some`, `None` by default. The attempt
   BEGINS at a relayed connection's establishment, where §13's
   eligibility is decided (no direct connection, no cooldown, one per
   peer, four in all; a relayed connection that fails it gets a
   protocol-less handler, so the far end's CONNECT finds nothing) and
   ENDS on the crate's outcome, on any direct connection to the peer
   coming up — the crate reports a success for its OWN dial only, and
   the initiating end of a punch the responder's dial completed
   otherwise retried its stalled dial to the crate's ceiling and
   reported the attempt failed beside a working path, measured — on
   the relayed connection closing (no cooldown), or at a ninety-second
   horizon, since the crate tells the responding end nothing of a
   failed punch. A punch dial's failure reaches the crate only while
   its attempt is in flight, so a finished attempt gets no further
   CONNECT round (measured: without the filter the retries reach the
   gate and are refused for the peer's backoff). Bound listeners are
   offered to the crate as candidates the moment they bind: the crate
   learns candidates only from what a peer's Identify observed, and a
   relay reached before this profile listened observed an ephemeral
   port. The runtime names the punched connection (`take_punched`)
   and announces `PeerPathChanged { relayed → direct, HolePunched }`
   for it. **The address-class boundary** (`DCUTR.md` §6, ADR-0052,
   architect-cto's decision on PR #102's round-1 risk): a punch
   candidate is a peer-supplied address this profile would connect to,
   so `is_punchable_address` — §7's boundary, with a private candidate
   admitted only beside a private listener of its family and no
   source-equality clause — is applied to what the wrapper learns,
   offers and dials, the last filtered at the pending hook before any
   socket (the crate's dial denied and the survivors reissued),
   `refused_by_class` naming the class when nothing survives. **What
   the wire test proved** (`tests/connectivity/tests/
   dcutr.rs`, two runtimes across a bare relay, both listening on the
   host's PRIVATE address — §6 refuses a loopback candidate whoever
   supplies it, so the punch is made over a private-range pair, and a
   host with no private interface runs neither punch-exchange test
   and says so): the circuit's establishment starting an attempt at each
   end, the circuit's listener initiating; every punch dial admitted
   with no refusal under `DcutrHolePunch`; the direct connection
   announced at both ends as the punch and not a second `Connected`;
   the initiator reporting the attempt succeeded and counting it, and
   no retry after the success; with DCUtR off at the responding end,
   the initiator's attempt failing (the CONNECT stream finds no
   protocol), the peer entering the cooldown, and its next circuit
   declined for it while the path stays relayed; a bare initiator's
   loopback candidate refused at the hook as `refused_by_class`, no
   connection at its listener, the gate's ticket taken back; a bare
   initiator's loopback candidate beside its private one removed and
   the punch made through the private one; a loopback-only subject
   sending no candidate at all; the offered listeners following the
   bound ones; an
   infrastructure-only source over a circuit starting no attempt at a
   destination with DCUtR on. **What it did not
   prove**: a punch that fails at the network (on one host every punch
   succeeds, SPIKE-004's limit), so the retry ceiling, the horizon and
   the concurrency ceilings rest on the wrapper's unit tests; the
   stability interval before a punched path counts as preferred (step
   9's; at step 8 `direct_stability_period` was carried in the
   settings and read by nothing); relay retirement after the upgrade
   (§13's last arrow, step 9's); and any NAT. **Two crate facts worth carrying**:
   the initiator's role-overridden connect landing on a listener
   stalls to the dial timeout and is the failure the crate would have
   retried, and `direct_to_relayed_connections` is never pruned at all
   — one entry per punch dial, success or failure, a leak in the
   pinned crate bounded by nothing but the attempt rate the wrapper
   imposes;
   a vendored patch under ADR-0051 is the shape of a fix if one is
   wanted. **Raised and settled the same evening**: a whole-list
   verdict at the hook composed with a private listener always offered
   would have refused a home-NAT node's CONNECT (its RFC 1918 listener
   beside its global mapping) whole at a global-only far end, every
   time — the topology DCUtR exists for; architect-cto chose the
   filter (ADR-0052 rule 5 as corrected), and the wrapper denies the
   crate's dial and reissues the survivors as its own, the backstop at
   the same hook; the composed case is measured on the wire with a
   bare initiator scripting a loopback candidate beside its private
   one;
9. direct-versus-relayed path preference/stability — §5's stability
   interval before an upgraded direct path counts as preferred, and
   §6's head-start before a relay route is raced. (§5's "no second
   `PeerConnected`", which the Swarm does NOT give — it reports a
   second `ConnectionEstablished` for the same peer when the punch
   succeeds, and the relayed connection survives beside it — was
   step 7's, above: the events are derived per logical peer from the
   open set, and step 9 only decides WHEN a change is announced.)
   **Built 2026-09-19.** The STABILITY GATE: the path derivation
   reads each open connection as a sample, and a punched direct one
   ranks below a relayed one until it has held for
   `direct_stability_period` (`DCUTR.md` §4's `direct_candidate`), so
   the relay stays the announced path and `PeerPathChanged {
   HolePunched }` comes from the runtime's tick once the interval has
   passed — or at the relayed connection's close if that comes first,
   the announced path always being a connection that exists; the
   DCUtR wrapper, measuring from the runtime's clock at establishment,
   counts a punched connection that closes sooner as a stability
   failure (`HolePunch { Unstable }`, the peer in cooldown) and one
   that holds as an upgrade. The RETIREMENT (§13's last arrow, §12's
   lost race): once a stable direct connection is the announced path
   — punched past its interval, or dialled, whose handshake is its
   evidence — the relayed connections to the peer are closed when no
   direct or directory exchange this profile started awaits its answer
   (`RelayedConnectionRetired`, once per connection); the reservation
   and the route stay. The rule reads "any stable direct" rather than
   "the punched one" because the review's bare far end retried its
   stalled punch dial after the attempt ended, and the second direct
   connection provided the path over the punched one — under the
   narrower rule the redundant circuit stayed open, and it does not
   idle out: request-response spreads a peer's streams over every
   connection to it. The HEAD-START (`transport/libp2p/CONNECTIVITY.md`
   §12): `DialPeer` reuses a healthy direct connection that CARRIES
   THE DATA PLANE (the relay's control connection is direct and
   infrastructure-only; the gate refuses it as before), dials the
   book's direct candidates first, and a circuit route only after the
   profile's `relay.client.direct_head_start` (750 ms) with no direct
   connection landed (`runtime/path_race.rs`), reporting a deferred
   circuit the gate refuses as a `DialFailed` since nobody holds a
   reply channel for it; a losing attempt is not cancelled, since the
   pinned Swarm cannot abandon a dial. **What the wire tests proved**
   (`dcutr.rs` over the private pair with a two-second interval,
   `path_race.rs` and `relayed_paths.rs` on loopback): after the punch
   the relay stays the announced path for the interval and the move
   comes no earlier than it, the relayed connection is then retired
   with the relay seeing its circuit close and the peer still
   connected; a retirement waits for a direct exchange in flight (a
   bare far end reading the request forever: no circuit closed until
   the subject's own timeout, then the retirement); a punched
   connection the far end closes within the interval leaves the relay
   preferred, the peer in cooldown, nothing retired; a dialled direct
   joining a relayed one retires the circuit; a live direct route wins
   with the circuit never dialled and a second ask dialling nothing; a
   black-holed direct route yields to the circuit no earlier than the
   head-start; a reserved relay asked for by `DialPeer` is refused
   `NotAuthorizedForDataPlane`; a deferred circuit refused after a
   revocation is reported. **What they did not prove**: cancelling the
   losing attempt (not available); the once-only retirement report
   under a slow close (a circuit closes within a tick on one host, so
   the flag's reading is the unit test's); that a peer's streams
   prefer the direct connection while two paths are open (§13 says
   they should; request-response picks by request id, and nothing here
   steers it — the retirement closes the window instead); and any
   NAT;
10. network-change invalidation/recovery. **Built 2026-09-19.** A
    network change is the RUNTIME's, not the AutoNAT client's: a
    change in the set of addresses the listeners have bound, compared
    without the interface-scoped ones after the first bind
    (`runtime/network_change.rs`), detected once at the listener event
    that changed it and reported; only a change that REMOVED an
    address invalidates (§14 item 1; an addition — a VPN, a wildcard
    listener's second address at startup — is offered and forgets
    nothing, the review's risk), and a removal is told to every
    subsystem in the same turn —
    with the client off too, which the client's own comparison (steps
    3 to 9) never covered. The AutoNAT adapter sends the verdict to
    `unknown`, publishes it (the relay target follows in the same
    turn), withdraws the advertised addresses, offers the listeners
    still bound again at once (not on the next tick, where a peer's
    claim about one would land as an observation) and returns every
    candidate to the sweep within one crate tick of JITTER
    (`NETWORK_CHANGE_JITTER_MS`, §14 item 6; step 3's `retest_all`
    re-tested at once); the DCUtR wrapper gives up every attempt in
    flight — it keeps its per-peer permit while the crate's rounds on
    the kept relayed connection run, and ends `Abandoned` with no
    cooldown whatever then reaches it (a landed punch excepted, which
    is `Succeeded`), since removed at once the
    crate's late outcome was charged to the peer's next attempt (the
    review's P2) — lifts every cooldown, and stops judging a punched
    connection in its interval; the runtime closes nothing
    (item 5) and holds no frame to replay (item 7); the consumer is
    told as `NetworkChanged { removed, added }`. (Rule since 2026-09-26: a control connection or reservation over an address in `removed` IS closed by the runtime at the change, and relay control connections carry a keepalive — `transport/libp2p/CONNECTIVITY.md` §14, item (5); the step-10 record above describes what shipped before that rule.) **What the wire test
    proved** (`dcutr.rs`, over the host's private interface, the
    client OFF): a private listener going away is reported with the
    departed address named, the first network-scoped bind is not a
    change, a second listener joining is reported and lifts nothing,
    the cooldown a peer earned on the old network is lifted
    so its next circuit begins an attempt, and the reservation stands
    so the relay accepts that circuit; an attempt in flight at the
    change keeps its permit (`inflight` stays one) and ends `Abandoned`
    with no cooldown when the relayed connection closes. **What it did
    not prove**: the
    AutoNAT verdict moving to `unknown` on a change (loopback yields
    no evidence to invalidate; the adapter's reaction — unknown,
    published, withdrawn, re-test due within the jitter, failure
    count reset — is its unit test's, and the runtime's one-line call
    is not observable on this host); an OS-made interface change (it
    arrives as the same listener events a command raises; binding an
    OS monitor is the Android step's); a change that leaves the bound
    set intact (not seen, by design); and any NAT. The first commit
    closed the previous pull request's round-2 P3s: one clock read
    per loop iteration for the settlement and the punch stamp and for
    the wrapper's tick and the stability sample, the policy-owner
    bullet, and `validate`'s doc.

### Mandatory invariants

- all behavior-originated dials pass DialAdmissionGate;
- connectivity-infrastructure peers never gain GossipSub/direct/endpoint/Kademlia authority merely by being connected, and the protocol set such a connection is OFFERED is restricted at the connection rather than answered at the request. **MET by `ClassGated<B>`** (`crates/transport/libp2p/src/class_gate.rs`).

  **Read this as EXPOSURE, not only authority**, because that is what made it easy to believe already done. Stages 6-10 built each data-plane entry point to classify its caller — direct ingress, the GossipSub publisher check, `build_answer`'s trust check, and the Kademlia driver's `try_admit` — so authority was refused throughout, and an implementer checking only that would have found the invariant apparently met. What was not met is that `SubstrateBehaviour` installed `direct`, `broadcast`, `endpoints` and `kad` on every connection uniformly, so an infrastructure-only peer was advertised those protocols and could open their substreams, and a refusal cost a parse and an accounting charge rather than a closed stream. **Four protocols, not three** — `kad`'s authority check leaves such a peer no routing seat, but it could still open the DHT substream and be answered, and an implementer working from a list of three would have restricted three.

  `ClassGated<B>` wraps all four. A `DataPlaneTrusted` connection is unaffected; any other class gets a handler built on `DeniedUpgrade`, whose `protocol_info()` is empty, and the inner behaviour is not consulted at all. Gating and advertisement are one fact rather than two: `Connection::new` reads the handler's protocol set and Identify advertises exactly that, so declining to install a handler is declining to advertise.

  **Measured**, by retaining an infrastructure-only inbound and reading its Identify: seven advertised names before, and `/ipfs/id/1.0.0` plus `/ipfs/id/push/1.0.0` after — Identify alone, which is what `transport/libp2p/CONNECTIVITY.md`'s matrix grants that class. **Read off a local `authorizes_for` mutation, and not reproducible from the tree AT THAT CLOSURE**: nothing could retain such a connection then, which is why the assay in `tests/connectivity` was the trusted-peer control and the wrapper's own unit tests carried the negative. Since Stage 11 steps 3 to 5 a retained infrastructure-only connection exists and its exact protocol set is pinned on the wire — `autonat_client.rs` (Identify and the dial-back protocol), `autonat_server.rs` (Identify and the dial-request protocol), `relay_client.rs` (Identify and the relay stop protocol) — while `kad`'s gating rests on the class gate's unit tests, since none of those profiles configures Kademlia.

  **A gating change closes the connection, in whichever direction it moves.** A handler is chosen once at establishment and libp2p never rebuilds it, so a connection whose peer crosses the data-plane boundary carries the wrong protocol set from that moment. Losing the trust is decided by `connections_to_close`, so the closure lands in `set_trust`'s ADR-0012 count; gaining it is decided by `ClassGated::poll`, since a promotion is not a revocation and is not part of that count. Both are ADR-0036's own instruction — close and re-establish "rather than allowing a transient privilege mix" — and the gaining direction is not merely under-privileged, because a peer holding one `Denied` and one `Allowed` handler is a pair `NotifyHandler::Any` can route a `kad` query into, where it is silently dropped. **The comparison is against the class the connection was ADMITTED under**, recorded on `OpenConnection`, and not against `Revoked::was` — which is what keeps ADR-0036's origin/class separation deciding something: a connection admitted while the peer was infrastructure-only has carried a denying handler all along, so nothing is stale and its origin still says whether it survives. Separately, `sync_broadcast_admission` blacklists a downgraded peer from the mesh, which rejects its MESSAGES while leaving `/meshsub/` registered, so that call is authority and this wrapper is exposure and neither substitutes for the other.

  **Step 3 must not regress this.** It reaches an infrastructure-only connection two ways at once — it dials a static AutoNAT server under `AutonatProbe`, which is the `attempt_dial` route (route 2, not the wrapped-behaviour route 1: the client emits no dial, as the step-3 note above records), and it must relax the inbound arm so the client can serve `/libp2p/autonat/2/dial-back`. Both produce a RETAINED infrastructure-only connection, which is the state this invariant now governs and which nothing before step 3 could produce. The `libp2p-connectivity` skill enumerates the three routes to such an origin; the ordering constraint they were written for is discharged, and what remains is that step 3 keep the restriction true rather than land before it.

- AutoNAT server dial-back candidate is literal IP, matches requester observed source IP, and rejects prohibited address classes;
- statically configured infrastructure is preferred for RELAY, and is what the profile guarantees to DIAL for AutoNAT (ADR-0035's Amendment 2026-09-09: the client can be given no server order, and it offers dial-request only on connections this profile opened, so a server that dialled us is not eligible); Identify-learned relay/probe promotion remains explicit opt-in for both;
- relayed pre-Noise accounting is charged to authenticated relay connection/PeerId plus global limits when original IP is unavailable;
- relayed destination trust is evaluated against the authenticated end PeerId, not the relay;
- a Relay v2 circuit or a DCUtR hole punch whose far end IS an
  infrastructure-only peer is refused, while a reservation with that
  peer and a circuit *through* it toward a trusted destination are
  admitted. A relay may carry a circuit without becoming a party a
  circuit may terminate at; who an exchange is WITH is a different
  question from who it is FOR (ADR-0036 Amendment 2026-09-03). **Met by
  step 2** (2026-09-04): `DialOrigin::names_application_destination`
  names both origins, closing D1 and D2. The REFUSED half is pinned by
  the contract test's table and by the spike harness at R3.5, R3.6 and
  R7.4; the ADMITTED half — a circuit *through* infrastructure toward a
  trusted destination — is pinned by
  `a_trusted_destination_is_admitted_under_every_origin`, which is why
  moving the origins costs the legitimate case nothing. Both halves are
  needed: either alone passes for a gate that refuses everything or one
  that refuses nothing;
- DCUtR upgrade emits path change, not false logical reconnect;
- relay path remains fallback until direct stability rules permit preference switch.

### Tests

Under `tests/connectivity` and `tests/security`:

```text
public <-> public
private -> relay -> public
private -> relay -> private
multiple relay reservations
relay failure/failover
AutoNAT abuse/SSRF cases
DCUtR success/failure
network change
infrastructure peer protocol exclusion
```

**Phase 8 reconciled (2026-09-19).** The matrix above, and
`transport/libp2p/CONNECTIVITY.md` §25's twenty required integration
tests, against what the tree pins — each item either named to the test
that proves it or deferred with the reason. Every wire test runs
between real peers over real sockets on one host: loopback, or the
host's private-range interface where a punch needs one. `tests/
security` is Stage 18's adversarial gate; the security rows this stage
owes are pinned where named below — the AutoNAT §7 boundary and the
class gate in `tests/connectivity`; the direct pre-Noise rate and slot
accounting in `stage5_dial_admission.rs`
(`a_source_past_its_pre_auth_rate_is_refused_before_noise` and the slot
tests); the RELAYED pre-Noise bucket — a circuit charged to its relay,
the D3 fix — in `preauth_gate.rs`'s unit tests, with no wire test of
its own.

- **§14 rows.** `private → relay → private` and `→ public`:
  `relayed_paths.rs`, `dcutr.rs`, `path_race.rs`, `relay_failover.rs`
  (on one host "public" and "private" are both loopback; the
  distinction is phase B's). `multiple relay reservations` and
  `relay failure/failover`: `relay_failover.rs`. `AutoNAT abuse/SSRF`:
  `autonat_server.rs` (a loopback dial-back target refused before any
  socket) and `autonat_client.rs`, with the §7 rule's own unit tests.
  `DCUtR success/failure`, `network change`: `dcutr.rs`.
  `infrastructure peer protocol exclusion`: the retained sets in
  `autonat_client.rs`, `autonat_server.rs` and `relay_client.rs` (each
  an exact list), the default-profile set and the downgrade close in
  `advertised_protocol_set.rs`, and the class gate's unit tests for
  `kad`.
  `public ↔ public`: **deferred to phase B** — needs two public
  addresses.
- **§25, by number.** 1 — **phase B** (public reachability; the warm
  target's policy half is `relay.rs`'s
  `the_target_follows_the_verdict_and_is_capped_by_the_maximum_and_the_population`).
  2, 3 — `relay_failover.rs`. 4, 6 — `dcutr.rs`'s cooldown test sends
  a direct message over the circuit after the failed punch. 5 —
  `dcutr.rs`'s upgrade test (the path moves and the circuit is
  retired). 7 — unit: `reachability.rs`'s
  `verified_needs_distinct_servers_and_one_server_twice_is_one_observer`
  and `verified_lapses_at_the_evidence_ttl_without_refresh`; **no
  evidence exists on loopback**, so the wire cannot show it (phase B).
  8 — unit: `autonat_driver.rs`'s
  `a_changed_listener_set_forgets_every_observation_and_retests_every_candidate`
  and `reachability.rs`'s `network_change_resets_to_unknown_and_clears_everything`.
  9 — the retained infrastructure-only connection's exact protocol
  set on the wire: `autonat_client.rs`, `autonat_server.rs`,
  `relay_client.rs` (Identify plus the one control protocol each and,
  since Stage 11, #129, `/ipfs/ping/1.0.0`; no
  data-plane protocol), `kad` by the class gate's unit tests, and
  `relayed_paths.rs` for the source refused over a circuit. 10 —
  `relayed_paths.rs` refuses an infrastructure-only SOURCE over an
  authorized relay; an unauthorized one is refused by the retention
  predicate the relayed inbound is judged by, `authorizes_for`, whose
  unit test `an_unauthorized_peer_keeps_nothing_under_any_origin`
  pins the `Unauthorized` arm — not by a wire test of its own. 11 —
  `relay_client.rs` (withdrawal within a second of the loss). 12 —
  `path_race.rs` (a deferred circuit's refusal reported), with the
  split by path pinned by `dialing.rs`'s
  `the_books_classification_keeps_the_callers_origin_off_a_circuit` and
  `path_race.rs`'s own unit test, the recorded origin of a relayed
  outbound by `a_relayed_outbound_is_judged_under_relay_circuit_whatever_dialled_it`,
  and the race's own `RelayCircuit` constant by the wire test through
  the gate's origin/address pairing rather than by a unit test;
  the root limits apply because
  every race dial passes `attempt_dial`, whose ceilings
  `stage5_dial_admission.rs` pins — by composition, no single test.
  13 — unit: the adapter's `network_changed` (verdict to unknown,
  published) and `relay.rs`'s target-follows-the-verdict test; on the
  wire `dcutr.rs`'s network-change test with the client OFF; the
  raised target is **not observed on the wire** (no evidence to
  invalidate on loopback), and the PeerId is the profile's by
  construction. 14 — `crates/transport/libp2p/tests/relay_hop_gate.rs` (exact ceilings; `relay_server.rs` until Stage 11, #129). 15 — by
  composition: a bootstrap entry grants no trust (Stage 9's exit
  gate) and an infrastructure-only peer is offered no `kad` protocol
  (item 9's class-gate tests); no single test names the co-location. 16 —
  `relayed_paths.rs` resolves the default endpoint over a circuit as
  `tests/direct-v2` does over a direct connection. 17 —
  `relayed_paths.rs`'s broadcast test (delivered over the circuit,
  the authenticated publisher the dialer); that the relay is nobody's
  mesh peer holds there by the fixture — a bare relay speaks no
  GossipSub — and for an InterWeave relay by `relay_client.rs`'s
  pinned set on the reservation connection, which offers no
  `/meshsub/`. 18 — `relay_failover.rs` (a dialer with no path left is
  answered `PeerUnreachable` at once); the mid-exchange case is the
  crate's request-response failure, pinned only as a timeout by
  `dcutr.rs`'s retirement test. 19 — `advertised_protocol_set.rs`
  (a downgrade closes the connection) and the class gate's unit test
  for the promotion. 20 — `relayed_paths.rs` (the refused circuit and
  the admitted one through the relay), `dcutr.rs` (no attempt toward
  an infrastructure-only source), `relay_client.rs` (the reservation
  with an infrastructure-only relay admitted).
- **Deferred to SPIKE-004 phase B, all for one reason** — no public
  address and no NAT on this host: `public ↔ public`, item 1, the
  evidence halves of items 7 and 13, and every row of the exit gate's
  NAT matrix. The stage cannot close on loopback evidence, and this
  record does not claim it can. **Phase B has since run the NAT matrix
  and `public ↔ public` (2026-09-26, closed by #130: the two relays
  verified by each other's probe); item 1's warm-relay half, item 7's
  evidence half and item 13's evidence half did NOT run there — no
  verified node held a warm reservation; the relays ran with a single
  AutoNAT server (`--distinct 1`) and no row observed a TTL, so neither
  distinct-server verification nor expiry was exercised on the wire;
  the interface-change client was never verified public — and stay
  open; the stage closed on that evidence with the limits
  named (2026-09-27, the closing record in the Prerequisite section).**

### Exit gate

The mandatory standard-v1 NAT/relay/hole-punch matrix passes. At this point the low-level network engine is complete.

Flip to `active`: `contracts/schemas/connectivity` (ADR-0049) — **stays
`approved` at this stage's close (2026-09-27)** and is named in Stage
12's exit gate instead; the `Met.` block below says why.

**Met (2026-09-27; the closing record is in the Prerequisite section
above).** The matrix passed as SPIKE-004 phase B on a chosen, measured
environment — `spikes/spike-004/phase-b/`, the NAT row in both RFC 4787
halves, the five node rows at the shipping substrate, the
interface-change row at #129's final code — with four limits the owner
deferred on 2026-09-26 and this record carries by name: the wild
hole-punch population rate, a public VM, a carrier's CGNAT, operationally
independent services. "The low-level network engine is complete" is read
with those limits: complete as built and proved on that matrix, not as
deployed on the Internet at large — the difference is the four limits,
the lists the closing record points to (the phase-B README's node-row
list, SPIKE-010's five) and the open fifth, and ADR-0034 §7's release
gate is where they are consumed. **"Flip to `active`" is NOT done here,
on ADR-0049's own rule** — `active` describes the current wire, and a
contract stays `approved` until an implementation exists: nothing under
`crates/` computes or emits a `ConnectivitySummary` (it is constructed
only by the schema-agreement tests), and the runtime's `PeerPath` has no
serde and no agreement test against `peer-path.schema.json`. Both stay
`approved`, as Stage 8 left `endpoint-config` and `message-received`,
and flip when the composition root serves them — the flip is a line of
Stage 12's exit gate (§15), behind a schema-agreement test for the
runtime's `PeerPath` vocabulary, so that a stage cannot close without
it. Not cleared by
this gate: the release gate; Stage 12's composition (no profile
constructs a behaviour yet); SPIKE-010's promotion into permanent
conformance tests; §25 item 1's warm-relay half, item 7's evidence half
and item 13's evidence half (not run in phase B).

## 15. Stage 12 — full TransportRuntime composition

### Objective

Combine the already-tested components behind neutral APIs.

### Activate

```text
crates/transport/composition
```

**Decided 2026-09-27 (architect-cto, on p2p-network-dev's four
questions before the composition batch, and a fifth ruled the same
day).** (1) **Where
`TransportRuntime` lives.** The neutral surface — `TRANSPORT.md`'s
operations and events as a trait and types — lives in
`crates/api/transport-api` (ADR-0045 rule 4: no libp2p there); the
implementation, `TransportRuntime`, in a new
`crates/transport/composition` depending on the libp2p backend,
`profile-config` and the discovery crates (rule 3: grouped by
responsibility — it is transport). It is a library: `apps/transport-daemon`,
the Android embedding and this stage's suites all construct it, and
`apps/` keeps to parsing inputs and binding lifecycle (rule 2).
`crates/transport/runtime` stays pure and below libp2p (the manifests:
libp2p depends on runtime, runtime on the four API crates only), so a
composition crate cannot live in runtime without a cycle, and it does
not belong in the libp2p backend by responsibility (rule 3; a backend
is one thing the runtime composes); the layout
tree and the Rust blueprint gain the crate in this change, the
blueprint's `transport_coordinator` moving to it. Owed with the
composition batch, p2p-network-dev's: the `planned_members` entry.
(2) **`tests/interoperability` at this stage** is two runtimes composed
from two different shipped example profiles exchanging direct and
broadcast, and the frozen `fixtures/` vectors decoding through the
composed runtime — as held at the close (2026-09-28; narrowed here
2026-09-30): the `direct-v2` and `gossipsub` frame vectors' payload
and media type, and the first vector's frozen message id in each
file, carry across; no other fixture is exercised and no codec crosses its layer
(the §15 closing record and the suite README say which parts travel
and which do not); the README's desktop ↔ Android and upgrade
matrices
and its "independent codecs" are Stage 17's interoperability scope
(§20's platform tests, which name them). Owed with the batch and
met: the suite README says which part is this stage's ("Stage 12
(this suite today)", 92bc3b26). (3) **The direct in-process
`LocalDataSession` / `LocalAdminPort` binding is this stage's** — the
Required suites below run the conformance against it first — and the
IPC adapter is Stage 13's. The in-process binding is the same adapter
Stage 17 embeds in the Android app (`LOCAL-CLIENT.md` names two
bindings, desktop IPC and Android embedded; this is the embedded one's
core, built here against the composed runtime and wired into the app
there, not built twice; §20's first item reads as that wiring). Owed
with the batch, p2p-network-dev's: `tools/checks/domain_fn_exempt.txt`'s
two stage-13 dates for their construction move to stage-12 with the
in-process binding named as the reader. (4) **Two
profile gaps composition meets are not schema amendments.** `mdns` keeps
`config: {}` — this decision's own choice, not ADR-0053's: the driver's
`MdnsSettings` (`ttl_ms`, `query_interval_ms`, `enable_ipv6`, with a
`validate` that refuses an interval above the 120 s clamp) exists and
ADR-0053 rule 3 names the 90 s interval a profile-settable default; in
v1 composition passes `MdnsSettings::default()` and exposes none of the
three, and exposing them later is a schema amendment validated by that
`validate`. The `embedded-android ⇒ no server roles, Kademlia client`
rule already stands in `config.schema.yaml`'s runtime cross-field
validation; what is missing is the `runtime` block's Rust model, which
this stage needs anyway to choose the composition — `profile-config`
models the block and enforces at parse the rules of that section the
model makes checkable — the android server-roles rule (tested with an
android example enabling a relay server), the android endpoint
reference, and the `stay-reachable` service-type rule where the
schema's literal leaves anything to check; the two `ipc.enabled` rules
wait for the `ipc` block's model (Stage 13's), and the last is a
derived diagnostic, exposed as one, not a refusal — conformance to the
schema in p2p-network-dev's lane; `shipped_examples.rs`'s header, which
says it does not judge `runtime`, moves with it. (5, ruled the same day) **Kademlia composes only on an
explicit `enabled: true`** until ADR-0034 rule 7's gate is decided:
deserialisation applies item 2's default and records that `enabled` was
implied, validation refuses the implied entry naming the gate (ADR-0034
Amendment 2026-09-27); mdns's `DiscoveryProviderNotImplemented` is
lifted entirely.

### Precondition

**The DNS transport is built into the Swarm — the `dns` feature on the
list AND the builder wrapping the base transport in it — before this
stage composes a profile that names a DNS host (recorded 2026-09-19;
the construction clause added the same day, below). MET 2026-09-20:**
the builder wraps the base transport (`.with_dns()` after `with_tcp`),
the refusal is lifted, and the test this paragraph asks for exists —
`crates/transport/libp2p/tests/dns_transport.rs` starts the real
runtime, dials a `/dns4` name under `.invalid` and asserts positively
on the resolver diagnostic; removing `.with_dns()` fails it. The six
examples below no longer draw `AddressHostNotBuilt`; what still
refuses any of them is a provider the build omits, judged separately.
One deployment-visible change came with it, recorded in
`static-bootstrap.md` §DNS ownership: a host with no resolver
configuration starts on an empty resolver and reports
`ResolverUnavailable` once (816e477; as first built it refused to
start). The text that follows is the record of the gap as it stood. Six of the ten
shipped examples under `architecture/config/examples/` name `/dns4`
hosts — `composite-discovery`, `human-android`, `human-desktop`,
`internet-reachability`, `kademlia-enabled`, `remote-bootstrap` — for
infrastructure, relays, Kademlia seeds and bootstrap peers, because
names are the design; four name none. The substrate is built `with_tcp`
alone (plus the relay client's transport when one is configured),
neither of which resolves a name, so such an address fails
`MultiaddrNotSupported`, is classified structural and is forgotten
rather than retried — Stage 11's `dns` obligation (§14) owns the gap,
and `discovery/providers/static-bootstrap.md` §DNS ownership records it
together with the rule that holds meanwhile: profile validation
refuses a `dns4`/`dns6` host in a build without `dns`, the way it
refuses an enabled provider the build omits — recorded 2026-09-19 as a
decision the code had yet to conform to, and conformed to the same day
on the same pull request (`profile-config`'s `AddressHostNotBuilt`,
judged wherever a peers list appears). So this precondition is
mechanical, not remembered — a profile this stage may compose is one
that validates in the build that composes it. Nothing dials a configured
name before this stage, which is why the gap is live only for learned
addresses today; composition is what would turn it into a configured
bootstrap peer discarded on first use. The feature was blocked by the
same dependency line as `mdns`; the owner ordered the `libp2p 0.57` bump
that clears it on 2026-09-19 and it has been taken. The bump cleared the
advisories, not the feature: enabling `dns` is a transport change with
no stage owner, one decision away — and this precondition makes it the
entry decision for a Stage 12 that composes the six, taken and landed
before they are composed. **The feature flag is not the transport, and the
obligation that proves construction lives here (2026-09-19).** Enabling
libp2p's `dns` feature only makes the transport available; the Swarm
builder must wrap the base transport in it, and today it builds
`with_tcp` and the relay client's transport and nothing else. A `/dns4`
dial in a build with the feature on and the builder untouched still
fails `MultiaddrNotSupported` and is forgotten. `tools/checks/
check_dialable_hosts.sh` pairs the root manifest's feature array with
`profile-config`'s dialable host set, so the refusal cannot be lifted by
the flag alone — and a grep cannot verify construction (five review
rounds on PR #108 measured seven ways a text search was wrong about
whether a transport was built, and the attempt was removed). So the
change that lifts the refusal carries **a test that builds the real
transport and asserts the error kind of a `/dns4` dial** —
`MultiaddrNotSupported` while the transport is unbuilt, another kind
once it is built — which needs the Swarm builder factored out of
`SubstrateRuntime`; that factoring is part of the same change, owned by
p2p-network-dev, not a spike (nothing is unknown, a type-level fact
needs a type-level proof). Until that test exists the refusal stays and
this precondition is not met, whatever the feature list says. One that composes only the four that name no DNS
host needs no `dns` and says so in its record (two of those four,
`connectivity-infrastructure` and `local-lan`, are refused today for an
omitted provider, independently of this).

**The root address-class funnel is built — ADR-0052 rule 5 (A
2026-09-25) — before this stage composes a profile that enables
`kademlia`, the relay client, `use_authorized_identify_servers` or
`use_authorized_identify_relays` (recorded 2026-09-25; MET on PR
#111's head the same day — the discharge is recorded below).** The blind re-review of PR #111 found five paths by
which a dial that extends its addresses through the behaviours reaches
a socket with no class predicate — Identify's crate-level address
cache, Kademlia's in-query FIND_NODE addresses and routing table, the
AutoNAT learned-server list, the relay reservation list, query-result
candidates leaving the driver — after two learn sites had been hooked
(ADR-0052 rule 8, the paragraph on what is not yet enforced). Read the
reachability precisely: the runtime's own `start` BUILDS Kademlia and
the AutoNAT client whenever its config enables them
(`crates/transport/libp2p/src/runtime/mod.rs`) and the relay client's
`build_behaviour` is production code; what does not exist is a
production CALLER — no non-test call of `start` under `crates/`, no
binary but the spike harnesses and `xtask` — so today the paths are
live in every test and spike that enables them and in no deployment.
This stage is the production caller, and it MUST NOT compose any of
the four until: the root funnel — a wrapper around the composed
behaviour, pruning the union the Swarm dials from — has landed with
its measurement committed as a test (the test is the record — it
re-measures on every CI run — and `SPIKES.md`'s committed-log rule
binds a pinned spike, not a crate test: a Kademlia dial extending
through the behaviours toward a loopback and a `/dns4` name opens no
socket, and does with the wrapper removed; measured 2026-09-25,
`crates/transport/libp2p/tests/root_funnel.rs`); the learn-site hooks
of the AutoNAT learned-server list and the relay reservation list have
landed with tests — the funnel does not cover them, because their
contents are dialled as EXPLICIT addresses, which the funnel passes
untouched (ADR-0052 rule 8, corrected 2026-09-25) — so the two opt-ins
are lifted by their hooks, not by the funnel; the operator set exists
(rule 9), so an operator's named seed routes; and rule 8's instance
list has been updated by that change. The owner chose on 2026-09-25 to hold PR #111 for the full
closure, and its head carries all of it: the funnel wrapping every
Swarm the runtime builds (eefacd4, 61c89bc; `tests/root_funnel.rs`),
the AutoNAT and relay learn-site hooks (03e5b11) and the
query-candidate hook (20fe4b7), the operator set seeded from the
profile (56c4e56, 748ce6a), Identify's cache disabled (a02c14d), and
ADR-0052 rule 8's instance list updated to say so. MET on that head,
2026-09-25. Were the PR to merge without any of them, this paragraph
would bind as written. A composition that enables none of the four needs none of
this and says so in its record. Mechanical where it can be: a check
pairing the funnel's test with the profiles this stage composes is
p2p-network-dev's to propose and devex-tooling's to wire; until one
exists this precondition is remembered, which is why it stands here
and in ADR-0052 both. One door of its own: discovery output reaches
the address book through the learn path, inside the boundary, never
through the operator's `AddAddress` command (ADR-0052 rules 8 and 9)
— a composition root that pipes `DiscoveryManager` candidates into
`add_address` launders every peer-supplied address past the boundary
and is refused at review. The API composition needs for that
did not exist until #135 (2026-09-27): `add_address` is the operator
door, and `tests/discovery-conformance`'s composition test used it
because it was the only door there was — a test topology, named as
such, not a pattern. The in-boundary learn command — `SwarmRuntime::learn`,
a peer-door command that takes a discovery candidate through the
boundary into the book — is built there, this stage's
obligation met before any profile composes a discovery provider whose
candidates must reach the book; the conformance test converts to it
on the same PR.

### Implement

```text
TransportRuntime
├── TrustPolicy
├── EndpointRegistry
├── SubscriptionRegistry
├── DirectAdmission/dedup/rate limits
├── DiscoveryManager
├── ConnectionManager/DialAdmissionGate
├── LocalDataSession / LocalAdminPort — the direct in-process binding
│   (Stage 13 adds the IPC adapter over the same boundary)
├── ConnectivitySummary — computed by the composed runtime from its
│   reachability, reservation, hole-punch and path state (the exit
│   gate's flip condition, from Stage 11's close)
├── Dial-gate introspection on the same status surface — established
│   connections, pending dials, scheduled retries and a peer's retry
│   state, the published policy revision, the bounded address and peer
│   tables' sizes (the runtime's `ConnectionManager` / `PolicySnapshot`
│   / `ConnectionPolicy` readers the domain-function ledger dates to
│   this stage; observability, outside the neutral contract)
└── libp2p backend
```

No libp2p types cross the transport/local-client boundary.

### Required suites

```text
tests/transport-contract
tests/local-client-conformance — against the direct in-process binding
tests/endpoint-routing
tests/interoperability — two runtimes from two shipped example
profiles exchange direct and broadcast; the `direct-v2` and
`gossipsub` frame vectors' payload and media type, and the first
vector's frozen message id in each file, carry across the composed
runtimes — the
scope held at the close, narrower than the "fixtures/ vectors decode"
first written (decided 2026-09-27, narrowed 2026-09-30; the platform
and upgrade matrices are later stages')
crates/transport/libp2p/tests — a schema-agreement test binding the
runtime's PeerPath vocabulary to peer-path.schema.json (the exit
gate's flip condition, from Stage 11's close)
```

Run LocalDataSession conformance first against the direct in-process binding.

### Exit gate

A complete backend satisfies transport/local-session contracts without desktop IPC, Claude, Slint, or Android.

Flip to `active`: `contracts/schemas/connectivity` (ADR-0049). **This
stage does not close until** the composed runtime computes a
`ConnectivitySummary` and exposes it through its own status query or
event (a runtime surface — Stage 13's IPC serves it later and is not
this condition) and a schema-agreement test binds the runtime's
`PeerPath` vocabulary to `peer-path.schema.json` (the schema's `none`
is the absence of a path, to be mapped by the test, not a new runtime
variant), and the same status surface exposes the dial gate's
introspection the Implement tree lists (the runtime functions the
domain-function ledger dates to this stage lose their exemption by
being read there, or are decided at the stage's ledger audit — kept
for the gates or removed — where two of them read one counter:
`PolicySnapshot::connections` is `ConnectionManager::connections`'
slot count read another way, and the surface reports established
connections, connection slots and pending dials once each); then both
flip
(carried here from Stage 11's close, 2026-09-27, where
`connectivity-summary` stayed `approved` because nothing computed one
and `peer-path` because the runtime type had no serde and no agreement
test). Both are items of this stage's Implement tree and Required
suites above. State (2026-09-27, #135): `SwarmRuntime::status` computes
the `ConnectivitySummary` and the dial-gate introspection on the
runtime's own surface, and `PeerPath` (moved to `transport-api`) has
serde and a schema-agreement test — the three conditions are met by
that PR, seven of the eight dated functions read there and the eighth
a duplicate accessor for the audit; the flip itself is this gate's act
at the stage's close, not before.

**Met (2026-09-28; the record, in architect-cto's words, of what
p2p-network-dev's draft claimed and the tree confirms).** The gate's
sentence holds on `origin/main` after the four build batches — #135
(5989459f), #137 (fe4da3d1), #138 (d902b86b), #139 (07b5d4bd):
`crates/transport/composition` composes a `TransportRuntime` from a
validated `ProfileConfig` — trust, substrate, the four discovery
providers (static, cache, mdns, kademlia), the learn-only candidate path
— and two composed nodes connect through static discovery
(`tests/composition.rs`,
`two_composed_nodes_connect_through_static_discovery`); every shipped
example composes and STARTS — every block `ProfileConfig` models
translated and every named provider constructed, the example projected
to those sections first (`transport` down to `connectivity`; `identity`,
`ipc` and `profile` dropped) — then shuts down (`tests/shipped_examples.rs`). The
direct in-process `LocalDataSession` / `LocalAdminPort` binding (decision
(3)) exists as neutral traits in `local-client-api` (`DataSessionBinding`,
`DataSessionPort`) with `InProcessBinding` over the substrate through
`SwarmCommander`, and `tests/local-client-conformance` runs
`LOCAL-CLIENT.md` §7's items 1–8 over two composed runtimes on real
sockets (`tests/in_process.rs`, nine tests), a revoked lease draining
nothing of the next holder and a dropped session releasing its lease
among them. `tests/transport-contract` validates a running composed
runtime's own `connectivity()` and reported `PeerPath` against their
schemas (`a_composed_runtimes_own_summary_and_peer_paths_validate`).
`tests/interoperability` (decision (2)) composes runtimes from the
shipped `human-desktop` and `human-android` examples and carries every
frozen direct and broadcast vector's payload and media type — and the
first vector's frozen id — intact across them (`two_example_profiles.rs`;
the same projection, plus one static-bootstrap entry each). The flip conditions were met by #135 and are
reached through the composed runtime since #137: `SwarmRuntime::status`
computes the `ConnectivitySummary` and the dial-gate introspection
(`tests/status_surface.rs`), `PeerPath` has serde and its schema-agreement
test maps the schema's `none` (`tests/peer_path_schema.rs`). The ledger's
stage-12 section holds no `stage-12`-dated exemption — `CandidateSet` is
crate-private and `PolicySnapshot::connections` removed (#139) — and one
`call` entry, `ReservationMap::outstanding`, read at
`direct_state.reservations.outstanding()`. Preconditions: the DNS
transport and the root funnel were MET before composition, as recorded
above; Kademlia composes only on an explicit `enabled: true` (decision
(5); `composition.rs`'s
`composition_refuses_an_implied_kademlia_default_and_runs_a_stated_one`
and `profile-config`'s
`kademlia_runs_on_a_stated_enabled_and_an_implied_default_is_gated`).

**What this stage did not prove, carried by name.** ADR-0034 §7's release
gate: a configured Kademlia default-on is undecided and an implied entry
is refused. Everything §14's closing record leaves open — SPIKE-004 phase
B's four deferred limits, the two lists it points to, the open fifth, and
`CONNECTIVITY.md` §25's three halves that did not run there: nothing here
measured reachability beyond one host. The profile's `transport.backend`,
`listen`, `limits`, `pre_auth`, `connection_policy`, `direct` and `pubsub` blocks
have no Rust model (`connectivity.rs`'s note) and are not composed from
a profile: a composed runtime listens where the test says, not where the
example does. Desktop IPC (Stage 13), the Android embedding (Stage 17), and
the desktop ↔ Android device, upgrade and independent-codec matrices
(Stage 17, §20). `tests/interoperability` does not decode frames: vector
endpoints, timestamps and frame bytes do not travel, and the
fingerprint, message-id and topic-key fixtures are not exercised there
— the codecs' own suites pin those bytes. `tests/endpoint-routing` was
not re-run against the composed runtime; lease and source-endpoint
behaviour through it is covered by the conformance suite instead. Fixed
structurally and untested end to end: the composition driver never
awaits a session command; GossipSub admission syncs on every retained
connection; held path events are flushed by the Swarm loop (a held
event needs direct-exchange slack a test cannot produce on demand). Open
items recorded in the reviews of #139 and #137 (findings in review
bodies, no thread left unresolved) and carried to the next change — on
#139: a session's close leaving its joins untested; the shutdown dropped
count unreadable after shutdown; `revoke_endpoint`'s two-lock notice
race; `open()` / `join()` cancellation paths; two doc slips; the
name-keyed `drain_endpoint` still public; on #137: two unmeasured cost
risks (the O(n) count outside the book; one publish per hand-over in a
retirement pass).

**The flip and the close (2026-09-28).** The owner closed the stage on
this record's evidence — the word given to p2p-network-dev in their
session and relayed (GZCoord `01a0e7d6-7c10-7b37-910d-2648e3035f9f`),
then to architect-cto directly; the owner's arming of the pull request
that lands this text is the approval on record, as Stage 11's was —
and `connectivity-summary` and `peer-path` flipped
to `active` as the gate's closing act (`contracts/schemas/connectivity`,
the manifest with them) and the status moved to Stage 13
(`stage-13-daemon-ipc`) in the same change.

## 16. Stage 13 — daemon and desktop IPC v2

### Objective

Bind the composed runtime to local clients through the IPC v2 boundary:
a profile-scoped daemon serving two owner-protected Unix sockets, a
client library implementing the same neutral traits the in-process
binding implements, and `transportctl`.

### Activate

```text
crates/local/ipc-server
crates/local/ipc-client
apps/transport-daemon
apps/transportctl
```

**Decided 2026-09-28 (architect-cto, on the owner's decisions of the
same day, before any Stage 13 batch).** The owner decided: `transportctl`
is the admin client over the admin socket AND the offline identity
backup/verify/restore commands (never over IPC, ADR-0033); Unix domain
sockets only, the Windows named-pipe binding carried by name; the IPC
method and event vocabulary becomes machine-readable contract BEFORE the
code; `profile-config` models every block `config.schema.yaml` declares;
`admin.status` joins the closed capability set and endpoint mutations
over IPC are a runtime overlay never written to `config.yaml` (persisted
since 2026-10-11, §20 gate (e), ADR-0028 A 2026-10-11; still never
written to `config.yaml`); the
production dependencies `tracing`, `tracing-subscriber` (apps and
`crates/local` only), `serde_norway` (promoted; the one YAML loader) and
`rpassword` (hidden phrase entry) are admitted through `deny.toml`,
`jsonschema` staying dev-only; a missing identity key is fatal unless
`--create-identity` and no key file exists.

(1) **Where the code lives (ADR-0045 rules 2, 3, 4).**
`crates/local/ipc-server` is a library **generic over the neutral traits**
(`B: DataSessionBinding + AdminBinding`), depending on `local-client-api`,
`ipc-protocol`, `transport-api`, tokio (`net`, `io-util`) and
`serde_json` — nothing under `crates/transport/*` and no libp2p: the
missing dependency edge is the structural half of this stage's exit
gate, because a server that cannot name the runtime cannot hold a second
lease table or queue. `crates/local/ipc-client` implements the same
traits over a socket (`IpcBinding`, `IpcSession`, `IpcAdmin`).
`apps/transport-daemon` is a composition root and nothing more: argv,
profile load, lock, key, `ComposedRuntime::start`, `runtime.sessions()`
handed to the acceptors, signals, shutdown. `apps/transportctl` composes
`ipc-client` (admin commands) and `profile-identity` with the profile
lock (identity commands). The lock facility lives in `profile-config`
beside `persist.rs`, because both apps use it. Not decided: the Windows
binding; where Stages 15 and 16 embed `ipc-client`.

(2) **A neutral admin trait, and one data-trait extension**
(`crates/api/local-client-api/src/binding.rs`). `AdminBinding { type
Admin: AdminPort; fn admin(&self, caps) }` and `AdminPort { port(),
status(), leases(), revoke_endpoint(), set_endpoint_enabled(),
set_default_endpoint(), shutdown(grace) }`, with the value types
`AdminStatus`, `LeaseRecord { endpoint, epoch, client_kind, session_id }`
and `EndpointAdminView`; `InProcessAdmin` implements it, and its
`shutdown` SIGNALS the owner — the composition root stops the runtime.
`DataSessionPort::query_endpoints(peer)` under `endpoints.query`: a
granted capability with no method is a dead grant. LOCAL-CLIENT.md's
frozen §7 items are not changed; item 7's runtime half becomes generic
over `AdminBinding`, which is what lets the conformance suite run it
against two bindings.

(3) **The catalogue is contract; the Rust mirrors it.** Every method
name, its params and result, every event type and body, `close` and the
version rules are `approved` schemas in `contracts/schemas/ipc/` before
the first code batch (25 concepts: `ipc/method` the closed eleven-name
catalogue, `ipc/request` binding each name to its params, `ipc/event`
each type to its data, `ipc/frame` 2.0.0 one envelope over ten classes).
`ipc-protocol` gets typed mirrors (`Frame`, `Method`, `Request`, the
results, `Event`, `HelloResponse`, `Close`) and ONE Rust table of method
→ authority domain → required capability; schema-agreement tests bind
names and capabilities in both directions. The capability a method needs
is stated in `LOCAL-IPC.md` §Method catalogue and in that table, not in
the schema: the contract meta-schema admits no such annotation.

(4) **Version negotiation.** `hello.ipc_version.major` accepts any
positive integer (hello 1.1.0), so an unsupported major is a well-formed
hello answered `close{VersionIncompatible, supported:[{2,0}]}`; for major
2 the server selects `min(client.minor, server_max_minor)` and returns
it in `hello_response`; minors are additive only — a new method, event
type or feature, emitted or accepted only when the negotiated minor is
at least the one that introduced it — and adding a field to a closed
shape is a major once the first production build speaks 2.0 (before it,
LOCAL-IPC.md §Version negotiation's pre-release clause; ADR-0017 A
2026-10-01); Stage 13 ships 2.0; the hello timeout is a protocol
constant (5 s), expiry closes with `Timeout`.

(5) **Admin operations in Stage 13** — `admin.status` (capability
`admin.status`, admin socket only, read-only),
`admin.endpoints.{list, revoke, set_enabled, set_default}`
(`admin.endpoints`), `admin.shutdown` (`admin.shutdown`) — and nothing
more. `set_enabled(false)` revokes a live lease with
`endpoint.lease_changed` and never auto-rebinds; the mutations are a
runtime overlay, lost on restart, and `admin.endpoints.list` says
`persisted: false` (as Stage 13 built it; since 2026-10-11 a persisted
overlay, §20 gate (e), ADR-0028 A 2026-10-11, `persisted: true` from
IPC 2.5). ADR-0032's trust and discovery/bootstrap
administration are carried to Stage 15 (§18) by name. `admin.status`
carries the raw detail `LOCAL-IPC.md` reserves for a diagnostics/admin
capability — the full `ConnectivitySummary`, the counters, the lease
count; data clients get the normalized `server_state` only, on connect
and on change, coalesced to at most one pending; the server derives it
from an `AdminPort` it mints for itself with `admin.status` (an
internal holding that grants no client anything) on each accepted
connection and from one server-wide timer at the keepalive interval
(negotiated or not), pushing only when the normalized view changed. Data-socket
diagnostics clients with configured read-only capabilities: carried — no
config field exists, and adding one is a schema amendment with a
security review.

(6) **Profile lock, stale sockets, peer identity.** One lock file,
`<state_dir>/profile.lock`, mode 0600, exclusive through
`std::fs::File::try_lock` (flock, stable since 1.89; the crate stays
`forbid(unsafe_code)` — it takes `libc` on Linux only, for the
`O_NOFOLLOW` constant), held by the daemon for its lifetime and by
`transportctl identity backup` and `restore` — so "the daemon is stopped"
is mechanical: a running daemon makes restore fail at once. The lock is
**released, never unlinked** — unlinking a flock file lets two processes
lock different inodes; the pid and start time written into it are
diagnostic text. Sockets live in `<runtime>/interweave/`, 0700, 0600; a pre-existing
directory is reused only when owned by the daemon's uid with mode 0700
(the peer-uid check compares against that owner), else fatal.
Only the lock holder removes a stale socket: a pre-existing path that is
a socket owned by the daemon's uid is unlinked and rebound; anything else
is fatal (failure-model.md's "IPC bind security failure"). Shutdown: stop
accepting → revoke leases → settle → close the Swarm → unlink both
sockets → drop the lock. (A 2026-11-17, the owner's word: the order gains
two steps, a refusal of new inbound direct before the first and a
hand-over of each session's queue before the leases go; `LOCAL-IPC.md`'s
shutdown order is the text, the fleet control-path run record's F1 the
reason, and the build is p2p-network-dev's, landed with the tests
`LOCAL-IPC.md`'s shutdown order names.) Peer credentials are a **MUST** on Unix: the
peer uid (`UnixStream::peer_cred`) equals the run directory's owner uid,
or the connection is closed before `hello` and counted. Admin-socket bind
failure does not take the data socket down (ADR-0037). Not decided:
flock on NFS homes; SPIKE-005 (a hostile same-uid process; not run);
group or service-account ACLs. This settles where lock metadata lives
(ADR-0028 said "runtime socket/lock", configuration.md "mutable state"):
the state directory, reachable offline without a runtime directory.

(7) **No whole-profile reload in Stage 13.** `configure()` runs once at
composition; the only runtime mutations are (5)'s per-endpoint ones,
which revoke only the affected lease; a profile change is a daemon
restart, which issues fresh epochs to every client. That answers
`direct.rs`'s "Stage 13 question". Hot reload (SIGHUP) and which leases
would survive it are carried (Stage 19, or a later ADR).

(8) **Queues, keepalive, cancellation.** The server adds NO queue
semantics: it drains `port.events(max)` with `max` the event lane's free
capacity, so nothing it takes waits anywhere but the lane and nothing it
leaves is anyone's but the binding's (A 2026-09-29: the bound joined the
neutral port because an unbounded drain made this sentence
unsatisfiable), so overflow is the binding's own drop-oldest-broadcast
and reject-direct-before-`Accepted` behaviour; `ipc.client_event_queue`
feeds `CompositionOptions.queue_bound`, `LocalDataSession::event_queue`
sizes the writer. Per-connection request concurrency is a protocol
constant (16 in flight; 48 more pending — together TRANSPORT.md's 64 outstanding
commands per client; past that `Overloaded`). Cancel: `CancelledBeforeDispatch` while the request
is still pending, `CancellationRaced` once handed to the binding.
Keepalive exactly as `LOCAL-IPC.md` says: one outstanding 128-bit nonce,
exact echo, close after `max_missed`, `require_for_endpoint_lease`
checked in `hello` before any lease. ADR-0019's waiter retention stays
unreachable — admission is synchronous in the Swarm loop and IPC does
not move it; the `debug_assert!` in `direct.rs` is the tripwire — and is
carried by name; the tripwire's own comment, which named the IPC
boundary as the stage, is corrected on the B1 pull request (#147).
**Carried (2026-09-29, B2 rulings):** `DataSessionPort::events()` is a
drain with no wake-up, so the server polls it at a crate constant (20 ms)
while the event lane has room — up to 20 ms added latency per event and
about fifty empty drains a second per idle connection; an awaitable
`events()` is a neutral-API change (both bindings, the conformance
suite), decided as its own batch after Stage 13, the constant retired
then. And `ipc.events_dropped_total` was omitted from `admin.status`
until a per-client drop count existed (its shape ruled 2026-11-04,
below; the per-session `session.losses` of 2.11 is not it, since a
session's ledger ends with the session and counts only a session that
joined): the composition runtime's
`Diagnostics.events_dropped` counts neutral events the runtime→consumer
channel refused, not a client queue's drops; a full session broadcast
queue drops its oldest copy to take the new one and reports
`SessionDrop::Full` (1e16b5d9), which the fan-out turns into a
`BroadcastDropped` notification and nothing counts. The count is its own small batch after
B2 — summing that notification's `sessions` in the composition runtime
and carrying it through `RuntimeStatus` to `InProcessAdmin` and a new
`AdminStatus` field, unless the notification's own drop makes the sum
unreliable, in which case the counter moves to the fan-out. Ruled
2026-11-04 (LOCAL-IPC.md `admin.status`, A 2026-11-04; p2p-network-dev's
batch, #554): the counter is kept at the
session queues' one push path, one for the profile, every copy any
session queue drops or cannot take, closed and unjoined sessions
included, monotonic since the daemon started; carried through the
runtime's diagnostics to `admin.status`, no minor, since the member has
been optional in `admin-status` 1.1.0 since 2026-10-01. Carried
with them: `close.schema.json`'s description lists the close reasons
without the limits refusal LOCAL-IPC §Close now names; it follows on
the next change that touches that schema.

(9) **UDS only.** `ipc-server` and `ipc-client` are `#[cfg(unix)]`;
`tests/ipc-v2` and `tests/desktop-e2e` are Unix-only. The Windows named
pipe, its ACL model and its peer identity are carried to Stage 15 (§18)
as not proved; `LOCAL-IPC.md` keeps the design text with "not in the v1
build". Not decided: macOS — `ProfilePaths::resolve` fails without
`XDG_RUNTIME_DIR` by design and no macOS runtime-directory rule exists,
so the v1 build claim is Linux.

(10) **`transportctl`.** Admin: `status [--json]`, `endpoints
list|revoke|enable|disable|default [<id>|--none]`, `shutdown [--grace
<ms>]`; exit code 3 when the daemon is unreachable, the lock probed to
tell "not running" from "socket missing" — a `try_lock` released at
once, and the daemon retries its own acquisition for up to 1 s before
failing fast, so a probe cannot fail a starting daemon. Offline identity, never a
socket: `identity backup` (takes the lock; the phrase to stdout only on a
TTY or to `--to-file <new path>` created 0600; emits a `RecoveryRecordV1`
validating against the active `identity/recovery-record`), `identity
verify` (no lock, no write; `--expected-peer-id` or the record),
`identity restore` (lock; `--new [--expected-peer-id <peer>]` →
`restore_new`; `--replace --replacing <stored peer> [--expected-peer-id
<peer>]` → `restore_replace`, which takes two identities — the one the
phrase must restore (IDENTITY-RECOVERY.md restore item 7's exact match),
given by the flag or by a recovery record on stdin, the two agreeing
when both are given (transportctl's own refusal), and the stored one it
replaces (item 8); A 2026-10-01, the earlier `--replace
--expected-peer-id` named only the first); the phrase is read from stdin
only, never argv, hidden on a TTY through `rpassword`. Gate: SPIKE-006
passed (2026-08-19 at libp2p-identity 0.2.14, re-checked by reading at
0.3.0); precondition P6 holds its 0.3.0 findings as production tests;
IDENTITY-RECOVERY.md's required tests map one to one in the last batch.
Not decided: SLIP-0039; `profile init`.

(11) **Logging and CLI.** `tracing` + `tracing-subscriber` (fmt, stderr) in `apps/*` and `crates/local/*` only — and, since the audit line of Stage 15's R2, `crates/transport/composition` for the audit and connectivity lines (A 2026-10-06; `crates/transport/runtime` and `libp2p` stay `tracing`-free and hand up kinds, not text); the level from
`observability.log_level` alone, no environment override;
`payload_logging: false` enforced by a test; the daemon runs in the
foreground (supervision is Stage 19); no `clap` — a small tested
`cli.rs` per app (the spikes' parsers are precedent, ADR-0045 rule 8);
exit codes 0 ok / 1 refused, the error code printed / 2 usage / 3
daemon unreachable / 75 the daemon's clean stop on SIGHUP, which its
systemd unit restarts (Stage 19, §22: a restart, not a reload);
`--json` prints the method's result object, so CLI
output is schema-validatable.

(12) **Daemon identity at startup.** Load the key; missing is fatal
unless `--create-identity` is passed and no key file exists; never a
silent new PeerId (failure-model.md); a lost key's remedy is `identity
restore`.

(13) **`profile-config` models everything `config.schema.yaml`
declares:** the whole `transport` block (`backend`, `listen`, `limits`,
`pre_auth`, `connection_policy`, `direct`, `pubsub`, beside the existing
`connectivity`), `ipc` with its three cross-field rules, the two
`runtime.deployment` ⇔ `ipc.enabled` rules, `identity` (`algorithm`,
`key_file` absent → the profile's identity file, absolute as written,
relative → joined to the profile's configuration directory (the document
naming it), never the working directory, and — A 2026-10-03, on
rust-ui-dev's R4, the check landing with Stage 15's batch 2 — refused
with a `..` component or inside the human client's directory
`ProfilePaths::human_dir()` (`<state_dir>/human`, Stage 15 Q3; lexical
at first, judged on disk with links followed since A 2026-10-05,
9256936d), so a configured key is not among the client's files
(ADR-0040); `key_protection`),
`profile` (`name` MUST equal the resolved profile; a mismatch is fatal)
and `observability`; `deny_unknown_fields` at every level. The
`shipped_examples.rs` projection and its `MODELLED` list are deleted in
both crates: every example parses whole. The daemon refuses an
`embedded-android` profile. A modelled value the runtime cannot yet
honour is refused at composition when it differs from the default,
naming the field (§15 (5)'s shape). `CompositionOptions::from_profile(
&ProfileConfig, &ProfilePaths)`; `listen` and the rest stay test-only
overrides. Not decided: new fields; mdns settings (still `config: {}`).

(14) **The domain-function ledger.** Every `stage-13` entry of the ledger
(`tools/checks/domain_fn_exempt.txt`; a count that moves with each
batch) ends the stage read by a named production caller (`crates/local`,
`apps` and composition count), re-dated with a reason naming its stage,
or removed; the three `ipc-protocol` functions whose only production
caller is `ipc-client` — `Cancel::new`, `Request::into_frame`,
`ResponseFrame::outcome` — are the ipc-client batch's obligation (B3):
they leave the ledger with that batch, not before, and the check's
name-match hole that let them drop is devex-tooling's fix. The close PR moves the status to `stage-14-…`, so
`check_domain_fns_are_called.sh` fails it on any leftover.

(15) **What flips at the close:** every `contracts/schemas/ipc` concept,
`endpoints/message-received` and `common/channel-id`;
`endpoints/endpoint-config` only if the whole-profile parse gains an
agreement test for it, else it stays `approved` and the record says so.

### Preconditions

Each is met by a test or check that records it, in the shape §15 set.

- **P1 — the catalogue is contract before the server.** The schemas of
  (3) are merged and `validate_contracts.py` is green; the `ipc-protocol`
  batch's `schema_agreement.rs` enumerates method and event names in
  both directions; the `ipc-server` batch branches only from a base
  containing that batch; devex-tooling's coverage check fails on any
  `ipc/*` schema no test names.
- **P2 — conformance is green on the in-process binding at the server's
  base, the admin half included**: `tests/local-client-conformance/
  tests/in_process.rs` runs the generic `AdminBinding` checks the
  admin-boundary batch adds.
- **P3 — the #139 items the server exercises are fixed first**:
  `revoke_endpoint`'s two-lock notice race (concurrent admin connections
  make it live), the `open()`/`join()` cancellation paths (a disconnect
  and `cancel` make them live), a closed session's joins released (a
  disconnect makes it live) — each with a named test; the rest of #139
  (the shutdown dropped count, the public name-keyed `drain_endpoint`,
  two doc slips) lands in the same batch or is carried explicitly;
  #137's two cost risks are carried.
- **P4 — every profile block is modelled before the daemon composes a
  shipped example**: `shipped_examples.rs` in both crates deserializes
  the raw YAML with no projection; a grep for `MODELLED` finds nothing;
  `runtime_rules.rs` gains the `ipc` rules.
- **P5 — the production loader, `ProfileLock` and offline path
  resolution exist before the daemon**: `profile-config/tests/lock.rs`
  (a second `try_lock` through a new `File` fails; a child process
  holding the lock blocks the parent; the lock is released when the
  child is killed) and a loader test.
- **P6 — SPIKE-006's three 0.3.0 findings are production tests before
  the identity commands** (the golden zero entropy → the frozen PeerId;
  the 64-byte `Keypair::to_bytes` never treated as entropy; the caller's
  buffer zeroed by `try_from_bytes`), in
  `profile-identity/tests/identity_lifecycle.rs`; whichever is missing
  is added in the profile batch.
- **P7 — dependency admission**: `tracing`, `tracing-subscriber`,
  `serde_norway`, `rpassword` pass `deny.toml` in the PR that adds each;
  the owner admitted them on 2026-09-28.

### Implement in order

1. the `ipc-protocol` mirrors of the catalogue (frame, hello response,
   close, method, request, results, event, negotiation);
2. `ipc-server`: acceptors tagging the authority domain before the first
   byte; peer-uid check; framing with the 128 KiB ceiling; the hello
   phase; limits; data dispatch over `DataSessionPort`; the event pump;
   `server_state`; cancel; keepalive; admin dispatch over `AdminPort`;
   disconnect closing the session;
3. `ipc-client`: the same traits over a socket, and the conformance
   suite's second runner;
4. `transport-daemon`: lifecycle in `lifecycle.md`'s order, the lock,
   stale sockets, logging, shutdown, exit codes;
5. `transportctl`: the admin commands, then the identity commands;
6. the ledger audit.

Owed with the batches, p2p-network-dev's: the `planned_members` moves
and the README status lines; the `admin-boundary` and `profile-model`
batches ahead of the protocol batch (they need no schema); in the
`admin-boundary` batch, the in-process binding producing
`LocalSessionEvent::PeerDisconnected` from the runtime's
`PeerDisconnected` — DONE in #162, after the audit: nothing constructed
that variant until then, measured as no `peer.disconnected` frame in
30 s on 60a1b977 — with `TransportEvent::PeerDisconnected` carrying the
`reason_class` `TRANSPORT.md` §Events declares (`policy`, when a trust
change closed every connection the peer held) beside the runtime's own
`closed` otherwise, which `transport-api` lacked:
a code gap against the contract, not a new decision, and the reason no
2.0 catalogue event is without a producer; the root
tokio features `net`, `io-util`, `signal` with the server; and, carried
from the `profile-model` batch (#145): `max_connected_peers` and
`max_connections_per_peer` — DONE in the composition-hardening batch
(#159), and decided at RETENTION, not admission
(`ConnectionManager::admits_retention`): a dial may name no peer and an
inbound's peer is known only once Noise has run, so the one task that
holds the open set counts distinct peers and connections per peer
exactly, while the total (`max_connections_total`) stays reserved at a
dial's admission, an inbound's at establishment, as before; composition translates both and no longer refuses
them off their defaults, and a discovery reconnect to a new peer waits
while the connected-peer ceiling is full instead of tearing a handshake
down each round (`retention_holds_each_peer_to_its_ceiling`,
`retention_holds_the_connected_peers_to_their_ceiling`,
`a_reconnect_waits_while_the_connected_peer_ceiling_is_full`); and
whether `address_backoff_*` becomes configurable at all — a contract
question first, since AutoNAT's re-test shares its constants (AUTONAT.md
§4); it runs at its default today — until then each of its two fields
is accepted at its default and refused off it, naming the field
(A 2026-11-14 — the re-test no longer shares them: on the owner's word
of that day, "no, 30 seconds maximum", a returned data-plane peer is
redialled within 30 s, ADR-0011 A 2026-11-14, so
`address_backoff_max` defaults to 30 s and the re-test keeps 30 s
rising to 5 min as its own numbers; both fields are still refused off
their defaults, and the phone's cost of the 30 s redial is carried as
not measured, CONNECTIVITY.md §12). devex-tooling's:
the fixture algorithm `ipc-v2-length-prefix-v1`; `check_component_status`
matching the apps' placeholder wording; a schema-agreement coverage
check; a cargo-metadata layering check (`ipc-server` and `ipc-client`
depend on nothing under `crates/transport/*` and no libp2p crate); CI
building the workspace binaries before the tests, and the Unix-only
suites.

### Required suites

```text
tests/ipc-v2 — raw-frame wire, handshake precedence, authority split,
  limits, keepalive, cancel; frames captured in both directions validate
  against their schemas; golden frames byte-exact
tests/local-client-conformance — items 1–8 and the admin half, ONE
  generic function per item, TWO runners (in-process; ipc-client →
  ipc-server → in-process), no binding-specific branch
tests/desktop-e2e — a second daemon fails fast and kill -9 leaves no
  lock; stale sockets replaced, a foreign file fatal; 0700/0600;
  restart gives fresh epochs and stale reply routes fail; admin/data
  separation live, kind=transportctl spoofing included; a payload marker
  never in the log at debug; two example-profile daemons exchange direct
  and broadcast over IPC; transportctl against a live daemon, restore
  refused while it runs
crates/api/ipc-protocol/tests — schema agreement both ways; every
  emitted frame validates against frame.schema.json
profile-identity — IDENTITY-RECOVERY.md's required tests, one to one
```

A foreign-uid peer cannot be tested unprivileged: unit-tested with an
injected uid; the real-OS case carried to Stage 18.

### Exit gate

IPC is proven to be only a serialization/process binding of
`LocalDataSession` / `LocalAdminPort` semantics, not a second behaviour
model — proved by (1) `tests/local-client-conformance` running the same
generic functions against `InProcessBinding` and against ipc-client →
ipc-server → `InProcessBinding` on real sockets with no binding-specific
branch; (2) `ipc-server` depending on no transport runtime crate (the
layering check); (3) the direct-acceptance-after-admission test passing
through IPC.

Flip to `active` (ADR-0049): every `contracts/schemas/ipc` concept,
`endpoints/message-received`, `common/channel-id`. **This stage does not
close until:** (a) every flipped schema has a schema-agreement test
binding its Rust mirror AND an instance test over frames captured from a
running daemon (`tests/ipc-v2`; for `ipc/event`, one captured frame per
event type of the catalogue); (b) `message.direct` data from a live
daemon validates against `message-received`, and join, leave and publish
carry `channel-id` through its agreement test; (c) the coverage check
passes with the flips applied; (d) `transport-daemon` starts from a
profile file alone in `desktop-e2e`, and the lock-conflict, stale-socket,
permissions, restart-epoch and admin/data-separation cases pass; (e)
`transportctl`'s identity commands pass IDENTITY-RECOVERY.md's required
tests; (f) the ledger audit leaves no `stage-13` entry — the close PR
moves the status to `stage-14-…` and `check_domain_fns_are_called.sh`
passes on it. The flip is the close's act on the owner's word.

Carried by name: to Stage 15 — the Windows named pipe, its ACLs and peer
identity; trust and discovery administration methods; persisting admin
endpoint changes; data-socket diagnostics-client configuration;
`DirectoryCache::forget`; client autostart of the daemon. To Stage 16 —
claude-channel's grant policy exercised through a real client. To Stage
18 — SPIKE-005; the foreign-uid real-OS test; `HandshakeSlot::source`.
To Stage 19 — hot reload; supervision units; flock on NFS. Unassigned —
ADR-0019 waiter retention (its tripwire in place); #137's two cost
risks; `tests/endpoint-routing` against the composed runtime; the three
structural fixes untested end to end (§15).

**Met (2026-10-01; the closing record).** Stage 13 closed on the owner's
word of 2026-10-01 — given in session, so the arming of the pull request
that lands this record is its approval on record — on the two
precondition batches B0a `admin-boundary` (#144) and B0b `profile-model`
(#145), the five batches merged in the order above — B1 `ipc-protocol`
(#147), B2 `ipc-server` (#151), B3 `ipc-client` (#154), B4
`transport-daemon` (#156), B5 `transportctl` (#157) — the composition
hardening (#159), the ledger audit (#160) and the `peer.disconnected`
producer (#162), and this record's evidence. The exit gate's three
proofs: (1) `tests/local-client-conformance` runs one generic function
per item against `InProcessBinding` and against ipc-client → ipc-server
→ `InProcessBinding` on real sockets with no binding-specific branch
(`in_process.rs`, `over_ipc.rs`; the items
`the_source_endpoint_is_the_senders_lease` … `a_directory_query_needs_its_capability`);
(2) `ipc-server` depends on nothing under `crates/transport/*` and no
libp2p crate (`check_ipc_layering.sh`, devex-tooling's); (3) direct
acceptance after admission through IPC is item 3/6 on the IPC runner.
The closing conditions: (a) every flipped schema has
`crates/api/ipc-protocol/tests/schema_agreement.rs` binding its Rust
mirror, and instance tests over frames captured from a running daemon —
`tests/ipc-v2/tests/wire.rs::every_frame_the_server_writes_validates_against_the_schema`
(hello_response, server_state, response, close, endpoint.lease_changed)
and `tests/desktop-e2e`'s `a_daemons_events_validate_against_their_schemas`
(message.direct, message.broadcast and, since #162, peer.disconnected,
each against `ipc/frame` and `ipc/event`), and `transportctl_against_a_live_daemon`'s
`--json` output for `admin-status` and `endpoint-list`; the result
bodies (`send-result`, `set-enabled-result`, `empty-result`) and the
client-direction shapes (`hello`, `request`, `method`, `payload`,
`capability`, every `*-params`) were bound by the agreement test only —
`frame.schema.json`'s `response.result` is `{}` and `wire.rs` recorded
only what the server wrote — until the capture was widened to validate
each `ok` response's result against its method's result schema and
every client-written frame against its schema, the condition the gate
states and this record does not relax (p2p-network-dev, #164:
every frame a client wrote or read checked against `ipc/frame`, each request against
`ipc/request` and its params schema, each `ok` result against the result
schema LOCAL-IPC.md's method table names, and
`every_method_is_answered_ok_and_held_to_its_schemas` answering all 11
methods with the union asserted to be the catalogue) — and the last
shape outside it until 6cce5b4e: `ipc/lease-changed`'s (`event_type`,
`data`) pair, which `wire.rs` held to `ipc/frame` alone and
`tests/desktop-e2e` excluded from its `ipc/event` pair check, is
validated on captured frames since the audit holds every captured event frame's pair to
`ipc/event` (p2p-network-dev, 6cce5b4e, folded into the pull request
that lands this record; between `tests/ipc-v2` and `tests/desktop-e2e`
every catalogue event type is held to `ipc/event` on a captured frame); `common/channel-id` is bound in
`transport-api`'s agreement test and reached in `ipc-protocol`'s by
`$ref`; (b) that test's
`message.direct` data validates against `endpoints/message-received` on
its own, and join, leave and publish carry `channel-id` through
`every_request_validates_against_its_catalogue_entry_and_params_schema`;
(c) `check_ipc_schemas_are_tested.sh` is green with the flips applied,
in the PR that lands this record; (d) `tests/desktop-e2e/tests/daemon.rs`
starts every daemon from a profile file alone —
`a_second_daemon_for_the_profile_fails_fast`,
`kill_9_leaves_no_lock_and_the_next_daemon_replaces_its_stale_sockets`,
`a_foreign_file_in_a_sockets_place_is_fatal_and_left`,
`a_daemon_serves_owner_only_sockets_and_stops_cleanly_on_sigterm`,
`a_restart_issues_fresh_epochs_and_stale_reply_routes_fail`,
`the_data_socket_grants_no_admin_authority_to_a_client_calling_itself_transportctl`,
`two_example_profile_daemons_exchange_direct_and_broadcast_over_ipc`,
`transportctl_against_a_live_daemon`; (e)
`crates/identity/profile-identity/tests/required_conformance.rs` maps
IDENTITY-RECOVERY.md's required items to their tests (item 8's
Claude-tools half has no tool before Stage 16, carried); (f) the ledger
holds no `stage-13` entry after #160 — its audit header remains as the
record of the audit — the status moves to `stage-14-human-core-ui`
(owner 2026-10-01, §17) and `check_domain_fns_are_called.sh` passes.

**The flip.** Every `contracts/schemas/ipc` concept (25),
`endpoints/message-received` and `common/channel-id` flip to `active`
(ADR-0049) with their manifests; `endpoints/endpoint-config` stays
`approved`: the whole-profile parse has no agreement test for it, as (15)
foresaw. The flip is the close's act on the owner's word; the owner's
arming of the pull request that lands this text is the approval on
record, as Stage 12's was.

**Measured, and carried as limits.** The pipelined bound: a socket's
share is bytes — `SOCKET_FRAME_ALLOWANCE`'s doc in
`tests/local-client-conformance/src/lib.rs` records the measurement
(2026-09-30, Linux, `net.core.wmem_default` 212992: 278 writes of
60–120 bytes, 167 of 300–600) — and no event count is promised. A gap this
flip opens, routed to the owner: LOCAL-IPC.md §Version negotiation's
pre-release latitude names an `approved` schema, and its major rule binds
once the first production build speaks 2.0 (ADR-0017 A 2026-10-01, one
bound); a flipped `ipc` schema before that build is named by neither
clause. The owner decides whether the flip or the first production build
is the bound; if the flip, ADR-0017 is amended to say so. (Decided
2026-10-07: the first production build is the bound for a flipped schema
as for an approved one — ADR-0017 A 2026-10-07.) The untried-address admission lift is once per
settled attempt (ADR-0011 A 2026-10-01). `peer.disconnected` had no
producer until #162, measured on 60a1b977 as no frame in 30 s with a
peer's daemon terminated. Carried from (8): an awaitable `events()` (the
20 ms poll ships); the per-client drop count behind
`ipc.events_dropped_total` (omitted meanwhile; ruled 2026-11-04 as one
counter at the session queues, §16's Stage 13 passage above, built by
p2p-network-dev's batch); `close.schema.json`'s
description listing the limits refusal. From ADR-0053 A 2026-09-30: the
mDNS rebuild's two rule-4 excesses and their closers. From #162's review
(0 P1, 0 P2, 5 P3, posted there), fixed before the close on the owner's
word of 2026-10-01 (fix-first), in the same PR that widened the capture
(#164): the `policy` reason class that outlived a revocation on two paths
(a restored and reconnected peer; a demotion followed by an
infrastructure-origin connection); the two invariant comments without a
test (the sweep in the loop, `closed_outright`'s "keeping any
connection"); a session's notice queue going with the session; the
evicted notice at the 64 bound counted (LOCAL-IPC.md §Push events item
4); `release_session`'s doc on an IPC disconnect. From #164's review
(0 P1, 0 P2, 1 P3): its P3 — `wire.rs`'s module doc said every frame
either way is audited while the audit walks only the frames a test read —
is closed in 6cce5b4e (the doc says what is audited: every frame a client
wrote or read; an unread frame is not), and of its three risks the first
(an event frame held to `ipc/frame` only) is closed with (a)'s last gap
above; carried to Stage 14: `sweep_policy_closed` scans open
connections per entry, bounded but quadratic under a mass revocation;
and "outlives its path by one iteration at most" (`mod.rs`) follows
from where the sweep sits, with no test pinning the iteration count. The close itself proved what the
stage had deferred: `error_contract_matrix`'s expiry test fired on the
status move, as it is built to, on seven ENDPOINTS.md handshake clauses
carried as `Proof::Stage(13)`; proving them found a wire defect — a data
hello claiming a malformed `EndpointId` closed `ProtocolViolation`, where
ENDPOINTS.md and LOCAL-IPC.md §Handshake item 1 name `InvalidArgument`,
because the claim's typed id failed the frame's parse before the claim
was judged — fixed in 70fab403 (the claim carries the id as written and
is parsed first among its checks; the wire suite gains the disabled,
kind-mismatch and malformed cases), and the seven rows plus the lease
section's once-unrepresentable malformed-id row cite
`each_handshake_refusal_has_its_code` (c81cc726), both supplied by
p2p-network-dev onto the close PR. LOCAL-IPC.md §Handshake states the
judging order that fix fixed in code (grammar, then the lease-free
capability checks, then the binding's claim; on the admin socket any
claim `CapabilityDenied` first), and `ipc/hello` moves to 1.2.0 with
the claim's id a string bounded alike by the schema and the mirror,
whose grammar the handshake judges, so the two answer one code for the
same well-formed JSON. That widening relaxes the schema — every frame valid before
stays valid — which LOCAL-IPC.md's pre-release clause does not name (it
covers an added property, a never-emitted one removed, and a change as
the two): it is taken in the pull request that flips the schema, on the
owner's arming as its approval, and the clause's silence on a pure
relaxation is routed to the owner with the bound question above. (Decided
2026-10-07: a pure relaxation is additive before the first production
build, a widening after it — ADR-0017 A 2026-10-07.) The "Carried by name"
paragraph above stands as written.

## 17. Stage 14 — first-party human application core/UI

### Objective

Bind the frozen `LocalDataSession` semantics to a first-party human
client with no libp2p and no UI-toolkit dependency below the view
layer: the neutral facade that owns the client's half of retention,
the store's application tables, the render model, the presentation
model and the reference Slint views — proved by the same generic
conformance functions running on an in-memory fake, a layering check,
and HumanChatV2 crossing two real daemons in both directions and both
forms.

This work may proceed in parallel with Stages 4-13 after Stages 1-3
are stable, but it may not claim network completeness until Stage 12
exists. Stage 12 is closed (§15); the code batches start when Stage 13
closes, because the workspace has one status value (P0).

### Activate

```text
crates/human/client-api           (new: types only — the facade's caller-facing vocabulary)
crates/human/transport-client     (new: the blueprint's neutral facade)
crates/human/ui-model
crates/human/ui-slint
tests/local-client-fake           (new: test-only)
tests/human-chat
```

Complete: `crates/human/store` (schema v5) and
`crates/human/chat-protocol` (the render model and the send-side
encoder). `crates/human/core` gains only `RowId`, `AppMessageId` and the
malformed-id error (from `human-store`, see (1)); otherwise it stands:
the retention state machine, `serde` only.

**Decided 2026-10-01 (architect-cto, on the owner's decisions of the
same day, before any Stage 14 batch).** The owner decided: Slint is
admitted under the Slint Royalty-free licence, in this stage, the
`deny.toml` licence entry landing in the PR that adds the dependency
(ADR-0039 names licensing as a revisit trigger; this is that revisit's
answer, and the Rust/shared-core boundary is not reopened); the
markdown parser is `pulldown-cmark` (MIT), features `tables` and
`strikethrough` only, behind a `chat-protocol` cargo feature `markdown`
that is OFF by default; `human-store` schema v5 adds `contacts`,
`contact_routes` and `conversation_index` with STATE.md's columns; the
status slug is `stage-14-human-core-ui`; p2p-network-dev owns the code
batches, and a native-client role is proposed to fabric-coordinator for Stage 15
onward — a recorded gap, not a blocker (created as `rust-ui-dev` by
agent-fabric#76 on 2026-10-01; its InterWeave remit is #163, to land
before Stage 15). Decided 2026-10-02, on p2p-network-dev's batch-6
question: the `client-api` crate of (1) and the identifier move into
`human-core`.

(1) **A facade owns the client's half of retention
(`crates/human/transport-client`).** The blueprint
(`human-client-cross-platform.md`, "Shared crate blueprint") names
`human-transport-client/ # neutral LocalDataSession facade`; the layout
document and this section omitted it, and `tests/human-retention`
says of cases 1 and 5 that "the client's half belongs to the stage
that builds the client". This is that stage. The facade is generic over `DataSessionBinding` and owns:
commit-pending → `send_direct` or `broadcast` → transport-terminal
(`TerminalCause::Accepted`, `TerminalCause::Published`); `events(max)` drain → `commit_unread` →
present; re-open with backoff when a binding's connection has ended
(`ipc-client` has no reconnect — a dead connection returns its end code
forever, and `open` again is the reconnect — and Android has no shell
loop to drive one, so the facade owns it); the degraded-storage reaction
(release the lease, suspend joins — STATE.md "Store health",
ADR-0044); and the byte-identical retry with the same transport
`MessageId` (ADR-0019: a direct retry reuses the same message ID; ADR-0050 rule 7: the same bytes). It depends on `local-client-api`,
`transport-api`, `human-core`, `human-store`, `chat-protocol` and
`client-api`; nothing under `crates/transport/*`, no libp2p, no `slint`.
Its caller-facing vocabulary — the types its events and operations
return or take, apart from its construction (`ClientConfig`,
`WallClock`) and the store handle (`HumanStore`, `StoreError`), which
stay where they are:
`OutboundStatus`, `OutboundUpdate`, `SendProblem`, `SessionProblem`,
`SessionState`, `Connectivity`, `Origin`, `Received`, `ClientEvent`,
`Diagnostics`, `Destination`, `SendError`, `RowError` — lives in
`crates/human/client-api` (A 2026-10-02), a types-only crate on
`human-core`, `transport-api` and `chat-protocol` (`Received` carries
the `HumanChatV2` envelope), the one vocabulary the facade returns and
`ui-model` names: `ui-model` may reach no `rusqlite` (P2), the facade
depends on `human-store` and so on `rusqlite`, and `human-core` must
stay unable to see a sender or an `EndpointId` (its manifest says why),
so the vocabulary that carries them lives beside, not inside, it. Only
`RowId` and `AppMessageId` — a row's and a message's names, never a
sender's — move into `human-core`, re-exported by `human-store`; the
malformed-id error moves with `AppMessageId` as `human-core`'s own; a
`RowId`'s constructor becomes public (hidden from docs) for the store's
use — Rust has no friend crates, so "store-minted" cannot survive the
move. What holds is narrower than "a fabricated id is refused": a value
no store minted is refused only while it names no live row, and a value
that coincides with a live row's number names that row (a `RowId`
carries no table), undetectably — so nothing outside a store may make
one, and the facade takes a `RowId` only from its own events.
`ui-model` stays presentation state only and models `reconnecting`; it
never re-opens.

(2) **The fake is a conformance runner, or it proves nothing
(`tests/local-client-fake`).** A test-only workspace member (every crate
is `publish = false`; `tests/support` is the precedent), implementing the
four neutral traits in memory, self-contained over `local-client-api`
and `transport-api` only — reusing runtime code would make the runner
test shared code against itself — with `FakeNetwork::pair(a, b)` holding
two independent lease tables, and scripted faults. It joins
`tests/local-client-conformance` as the THIRD runner (`tests/fake.rs`
beside `in_process.rs` and `over_ipc.rs`): the same generic functions,
no binding-specific branch. Every conformance item is a local-semantics
claim a pair-wired fake can honour; what a fake cannot honour is not an
item — "Noise proved the peer" is asserted from configuration, and the
real `Timeout`, `PeerUnreachable`, `RemoteEndpointUnavailable` and
`UnauthorizedPeer` outcomes are injections. The fake's README says so,
and the stage record states the limit: the UI's error mapping is proved
TOTAL over `TransportError`, not REACHABLE; reachability stays with
`tests/direct-v2` and the end-to-end suites. A fourth runner,
`ipc-client → ipc-server → fake` (real IPC, no libp2p; `over_ipc.rs`'s
`Served::start` becomes generic), is optional. `ipc-server`'s private
`fake.rs` — a call recorder with fault hooks, a different purpose — is
not migrated in this stage.

(3) **The render model and the encoder live in `chat-protocol`.**
ADR-0050 puts the envelope codec, the subset validator and the bounded
decoder in one shared library consumed by desktop, Android and the
Claude bridge; `chat-protocol`'s README left the subset "with whatever
pins a CommonMark parser". This pins it: behind the `markdown` feature,
a renderer-independent block tree with the bounds applied after
parsing — nesting 16, tables 256 × 32, link schemes through
`is_allowed_link_scheme`, raw HTML as literal text, images inert,
over-bound input → the source as plain text, never a rejected
envelope — and a parse bounded by the decoded input
(`MAX_DECOMPRESSED_BYTES`). The bridge decodes and never parses the envelope
(`CHANNEL-EVENT.md`: decoding is representation, not application
parsing; ADR-0050 rule 6, which had the shared library validate the
subset for the bridge too, is amended with this record to say so), so
the feature is off by default: `cargo tree -e normal` on the bridge
crates under default features names no parser — a dependency-graph
claim, not an artifact claim, since a workspace-wide build unifies
features; the default-feature graph check over `crates/claude/*` and
`apps/claude-channel` — the bridge's composition root, whose own manifest
could enable the feature — is devex-tooling's, beside the human-layering
guard. The send side gains `encode_outbound(&HumanChatV2, max_payload_bytes) →
Result<Encoded, EncodeError>`: raw unless over the payload limit, compressed only
up to `MAX_DECOMPRESSED_BYTES` (before batch 3 only the predicate
`sender_may_compress` existed and the compressor lived under
`cfg(test)`; `encode_outbound` lands with #166). The 23 frozen envelope vectors stay in
`fixtures/human-chat-v2/human-chat-v2-envelope.json`, run by
`crates/human/chat-protocol/tests/frozen_envelopes.rs`;
`tests/human-chat` gets what does not exist: render fixtures at the
bounds (16/17 levels, 32/33 columns, 256/257 rows), the spec-example
subset for the two extensions, a linearity scaling test, the exercise
of frozen decode-direction compressed vectors and the cap-abort vector
that land in `fixtures/human-chat-v2/` (ADR-0050's placement, with a
`verify_fixture_vectors.py` algorithm entry — the verifier scans only
`fixtures/`), and the schema-agreement
test against `human-chat/envelope.schema.json` in both directions —
today only `tests/transport-contract`'s negative boundary loads that
schema. A block nesting LEVEL is one blockquote or one list (a list and its
item are one level); an inline level is one emphasis, strong,
strikethrough, link or image nested inside another; each kind is bounded
at 16, counted separately, and the 16/17 fixtures cover both;
HUMAN-CHAT.md says so from this date.

(4) **Schema v5 stays content-free.** `contacts` and `contact_routes`
carry display names, notes and route labels (PeerId + EndpointId per
route, ADR-0043: a contact groups routes locally and is not
transport-authenticated; trust display state is NOT stored, and has no
source in this stage: `AdminStatus` carries no per-peer trust and
ADR-0032's trust administration is Stage 15's — §16 carried it there —
so `ui-model` renders trust as "not verified by this client" until
then, never an invented value; `contact_routes.last_seen` has no defined
source either and stays NULL until one is decided). Schema v6, with batch
5, adds `pending_outbound.transport_message_id NOT NULL` — the retry's
transport `MessageId`, minted at commit-pending (HUMAN-CHAT.md
§Compression, A 2026-10-01). `conversation_index` is admitted on the owner's
word under RETENTION.md §5's "content-free application metadata":
`title` is user-set or a contact display name, never derived from
message text; `last_activity` is a timestamp only. `REQUIRED_TABLES`,
`EXPECTED_SCHEMA` and `INTERNAL_INDEX_OWNERS` learn the three tables
with their exact columns — `verify_shape` checks columns only for tables
in `EXPECTED_SCHEMA`, so a table named but not shaped would open with
any column — and the guard KEEPS refusing a history-shaped table: beside
the existing `messages` refusal test, a test opens a `conversation_index`
with an extra column and is refused. The migration v4 → v5 is transactional, and the
`tests/human-retention` cases 1–12 and 14 are unchanged and green.

(5) **Connectivity is read, never inferred.** `SessionEvent::Local` is
`EndpointLeaseChanged` and `PeerDisconnected`; `ConnectivitySummary`
carries aggregate counts; the runtime's `ConnectivityChanged` reaches
IPC only as a `server_state` push (LOCAL-IPC.md) — health and the
connectivity counts — which `ipc-client` discards, and `PeerPathChanged`
reaches no IPC frame at all except as those counts; no local-client
event carries either. So the human client holds a
read-only admin connection with capability `Status` only, beside its
data connection — the two IPC slots LOCAL-IPC.md already counts — and
`ui-model`'s connectivity state is a projection of `admin.status` plus
the two local events. Weighed and not taken in this stage, two things: surfacing
`server_state` through a new `SessionEvent::Local` variant — the
data-plane connectivity channel LOCAL-IPC.md designs — because it amends
LOCAL-CLIENT.md and the in-process binding; and a per-peer path event,
which no IPC frame carries today and would amend both LOCAL-IPC.md (the
frame) and LOCAL-CLIENT.md (the event vocabulary). Both are carried to
Stage 15: the `server_state` surfacing (a LOCAL-CLIENT.md amendment and
the in-process binding) and the per-peer path event (a LOCAL-IPC.md and
LOCAL-CLIENT.md amendment). The
human-client-ui.md §13 bullet "DCUtR path change does not create a
duplicate logical connection/conversation event" is proved at the model
level only until then.

(6) **The flip's evidence is a library-composed first-party client.**
`apps/human-desktop` is Stage 15's (§18). The two-daemon proof is
`tests/desktop-e2e/tests/human_chat.rs`: facade + store + chat-protocol
+ ui-model over `ipc-client`, against two `human-desktop.yaml` daemons,
reusing `daemon.rs`'s harness (its `Home`, `Daemon` and `example()` are
private today and move to `tests/common/mod.rs` first). HumanChatV2
crosses direct and broadcast, plain and a real `;ce=br` frame — a
compressible envelope above the 48 KiB direct payload limit and below
`MAX_DECOMPRESSED_BYTES`. Stage 15 re-runs it with the shipped binary.
The flip is the close's act on the owner's word (ADR-0049).

(7) **`ui-slint` lands after the flip evidence.** A toolkit problem must
never hold the contract flip hostage: the Slint batch (8) follows the
proof (7), and if Slint is unresolved at close, `ui-slint` is carried to
Stage 15 with the reason — together with the §13 accessibility-tree
bullet, which only `ui-slint` can test — and the stage closes on the
facade, the model and the proof.

### UI/domain states

At minimum:

```text
pending
retrying
transport accepted/published
unread
read
kept
connectivity/path state
reconnecting
PeerId trust state
EndpointId route label
```

No UI state may imply remote human read/processing without a future
application-level receipt protocol. Connectivity is read from the admin
`Status` capability, never inferred from the data session; trust state
has no source until Stage 15 (4).

### Development rule

Build and test UI against a fake/in-memory LocalDataSession first —
the conformance-proven fake of (2), not an ad-hoc mock. UI code must not
wait for or directly depend on libp2p. Envelope-level conformance stays
in `tests/human-chat`; UI tests assert presentation state only.

### Preconditions

Each is met by a test or check that records it, in the shape §15 set.

- **P0 — sequencing.** Stage 13 is closed and the status reads
  `stage-14-human-core-ui` (`check_stage_status.sh`); §17's "may
  proceed in parallel" is design, not code, until then.
- **P1 — the fake is conformant before anything is built on it**:
  `tests/local-client-conformance/tests/fake.rs` green; the facade and
  `ui-model` batches branch only from a base containing it.
- **P2 — layering is a check, not a manifest comment.** devex-tooling
  generalises `check_ipc_layering.sh` (its guarded list and
  `test_check_ipc_layering.sh` are the precedent) into a human-layering
  guard: `human/core`, `chat-protocol`, `store`, `client-api`,
  `transport-client` and `ui-model` name nothing under
  `crates/transport/*`, no `libp2p*`, no `slint*` in their normal and
  build graphs; `client-api` and `ui-model` name no `rusqlite`; among `crates/human/*` only `ui-slint`'s graph names
  `slint`, no other workspace member declares `slint` directly, and an
  app (`apps/human-desktop`, `apps/human-android`) reaches it only
  through `ui-slint`; a listed crate absent from the tree passes only
  while it is in `planned_members` and fails otherwise, so the guard
  never passes having checked nothing (devex-tooling's wording,
  2026-10-01, binding from then).
- **P3 — dependency admission**: `pulldown-cmark` and `slint` each pass
  `check_dependencies.sh` in the PR that adds them, the Slint licence
  entry in that PR; every new member joins `[workspace].members` with
  its tests (§26), and its README — the landing-zone README batch 2 adds
  for `transport-client`, the placeholders of the others — is rewritten
  in the same PR (`check_component_status.sh`).
- **P4 — the subset is pinned before `ui-model` renders**: the
  `tests/human-chat` content of (3), the fixtures README's vector count
  corrected to the 23 `frozen_envelopes.rs` asserts (done in this
  record's PR).
- **P5 — v5 before the facade**: the migration, the shape guard and
  the unchanged retention cases of (4).
- **P6 — the status language holds structurally**: one test enumerates
  every user-facing delivery label and asserts none reads as read, seen
  or processed; exhaustive matches over `TransportError` and the
  outbound states (human-client-ui.md §5, §12).

### Implement in order

1. the record: this section; the layout document gains
   `human/transport-client`; HUMAN-CHAT.md defines a nesting level; the
   fixtures README count (architect-cto);
2. `tests/local-client-fake` and the third conformance runner; the
   fourth runner if cheap; `planned_members` gains
   `crates/human/transport-client` with a landing-zone README
   (p2p-network-dev);
3. `chat-protocol`: the `markdown` render model, `encode_outbound`, the
   frozen compressed vectors in `fixtures/human-chat-v2/`, the
   schema-agreement test; render fixtures and the conformance tests in
   `tests/human-chat` (p2p-network-dev; parallel with 2);
4. `human-store` v5 (p2p-network-dev; parallel with 2 and 3);
5. `transport-client` against the fake: outbox, inbox, re-open and
   backoff, the degraded reaction, the byte-identical retry; retention
   cases 1 and 5 get their client (p2p-network-dev);
6. `client-api` first (the vocabulary crate, the id move with
   re-exports, its `planned_members` entry and README; devex-tooling
   supplies the human-layering guard's growth — `client-api` in
   `GUARDED` with the no-`rusqlite` rule, header and message updated),
   then `ui-model`: the ten states; `TransportError` → error class;
   EndpointId as a route label only; connectivity; human-client-ui.md
   §13, one named test per bullet, against the fake (p2p-network-dev);
7. the proof: the harness extraction, then `human_chat.rs`; captured
   payloads validate against the envelope schema (p2p-network-dev);
8. `ui-slint`: views bound to `ui-model`; the §13 accessibility-tree
   test (p2p-network-dev);
9. the ledger audit and the close (architect-cto).

Owed with the batches, devex-tooling's: the human-layering check (P2;
landed with batch 2, its list growing by `client-api` in batch 6);
the bridge's default-feature graph check of (3);
a `human-chat/*` sibling, or a generalisation, of
`check_ipc_schemas_are_tested.sh` (generalised and renamed
`check_schemas_are_tested.sh`, FAMILIES ipc and human-chat, landing
with batch 3); `verify_fixture_vectors.py`'s brotli
decoder available in CI; `check_component_status.sh` on each rewritten
README. Owner-level: the `rust-ui-dev` remit (#163) landing before
Stage 15; the Slint transitive graph under `cargo deny` before
the admitting PR.

### Required suites

```text
tests/local-client-conformance — THREE runners (in-process; ipc-client →
  ipc-server → in-process; fake), ONE generic function per item, no
  binding-specific branch
tests/human-chat — render fixtures at the bounds, the spec-example subset
  for tables and strikethrough, linearity, frozen compressed and
  cap-abort vectors, envelope schema agreement both ways
tests/human-retention — the store-half cases 1–12 and 14 unchanged;
  client-level tests for cases 1 and 5 are added beside them, in
  `transport-client`, with the facade as the client they describe
crates/human/ui-model — human-client-ui.md §13, one named test per
  bullet, against the fake; the delivery-label enumeration (P6)
tests/desktop-e2e/tests/human_chat.rs — two daemons, HumanChatV2 direct
  and broadcast, plain and compressed, both directions
```

The fake's limit, stated once more because a green runner invites the
opposite reading: it proves the client's handling of every outcome is
total; it proves nothing about which outcomes the network produces.

### Exit gate

The same neutral port semantics drive a first-party client with no
libp2p or UI-toolkit dependency below the views — proved by (1) the fake
and the real bindings passing the same generic functions; (2) the
human-layering check; (3) HumanChatV2 crossing two real daemons.

Flip to `active` (ADR-0049): `contracts/schemas/human-chat/envelope`.
**This stage does not close until:** (a) the fake runner is green on the
same generic functions with no binding-specific branch; (b) the flip's
evidence exists — the envelope schema-agreement test, and an instance
test over payloads captured from the live two-daemon proof, direct and
broadcast, plain and compressed, with the coverage check covering
`human-chat/*`; (c) the human-layering check passes and `ui-slint` is
the only crate naming `slint`; (d) every human-client-ui.md §13 bullet
maps to a named test — the Android render-parity bullet carried to Stage
17, the trust-mutation bullet carried to Stage 15 with ADR-0032's trust
administration, the accessibility-tree bullet carried with `ui-slint`
when (7) applies, restart survival proved by reopening a store file here
and by a real process kill at Stage 15; (e) the facade covers pending, accepted and
published, unread, read, kept and degraded storage against the fake, and the `AcceptedV2` →
unread-commit handoff window is recorded as carried, not closed; (f) the
ledger audit leaves no `stage-14` entry in `domain_fn_exempt.txt` — the
close PR moves the status to `stage-15-…` — noting that
`check_domain_fns_are_called.sh` is scoped to `crates/api/*` and the
runtime, so `crates/human` is outside it and is not widened into it
here. The flip is the close's act on the owner's word.

Carried by name: to Stage 15 — the shipped `apps/human-desktop`
re-running the proof; the real process-kill restart case; the trust read
and the §13 trust-mutation bullet, with ADR-0032's trust administration
§16 already carried there; the `server_state` surfacing as a
`SessionEvent::Local` variant (a LOCAL-CLIENT.md amendment and the
in-process binding) and the per-peer path event on the local-client
surface (a LOCAL-IPC.md and LOCAL-CLIENT.md amendment); `ui-slint` and
the §13 accessibility-tree bullet if unresolved at close; the ipc-server
fake's migration; splitting `PeerUnreachable` into a pre-dispatch code
and an outcome-unknown one, and the local and remote halves of the
shared refusal codes (TRANSPORT.md §Error model, Dispatch state,
A 2026-10-02: vocabulary changes on an active contract, p2p-network-dev's
substrate). Owed on #167 before it arms, p2p-network-dev's: the facade
reads the outcome-unknown class as the contract does — `Timeout`,
`CancellationRaced`, `PeerUnreachable`, `BackendUnavailable`,
`ShuttingDown`, `ProtocolViolation`, `Internal` are unconfirmed and
sticky across attempts; at b82e89bd (the facade as b5052ad2 wrote it)
only the first two are. To Stage 17 — the Android render-parity bullet. To the
owner — the `rust-ui-dev` role's binding before Stage 15 (#163); a privacy review of `conversation_index`
and of `contact_routes.last_seen` with Stage 15's UX evidence; the
`AcceptedV2` → unread-commit handoff window, accepted and not closed
(ADR-0044).

**Met (2026-10-03; the closing record).** Stage 14 closed on the owner's
word of 2026-10-03 — given on the arming of the pull request that lands
this record, which is its approval on record, as Stage 13's was — on the
record (#161, with ADR-0050 A 2026-10-01), the batches merged in the
order above — 2+4+3 (#166: `tests/local-client-fake`, the third
conformance runner, `human-store` v5, `chat-protocol`'s render model and
`encode_outbound`, the frozen compressed vectors), 5 (#167:
`transport-client`, and `human-store` v6 — the retry's transport
`MessageId` column, HUMAN-CHAT.md A 2026-10-01 — one version past what
(4) decided, in the same stage), 6 (#168: `client-api` and `ui-model`),
7 (#169: `human_chat.rs`) and 8 (#170: `ui-slint`) — the `rust-ui-dev`
remit (#163), and this record's evidence. The exit gate's three proofs:
(1) `tests/local-client-conformance/tests/fake.rs` calls the same 12
generic functions `in_process.rs` and `over_ipc.rs` call — every
`pub async fn … <B: DataSessionBinding>` of
`tests/local-client-conformance/src/lib.rs`, from
`the_source_endpoint_is_the_senders_lease` to
`a_directory_query_needs_its_capability` — against
`tests/local-client-fake`, adds tests of the fake's own faults beside
them (`a_dropped_far_end_is_peer_unreachable`,
`a_stopped_far_end_is_peer_unreachable_not_backend_unavailable`,
`a_queue_bound_over_the_ceiling_is_refused_at_pair`), and has no
binding-specific branch in the generic functions; (2)
`check_human_layering.sh` (devex-tooling's) walks `store`,
`transport-client`, `ui-model` and `client-api`; (3)
`human_chat_crosses_two_daemons_direct_and_broadcast_plain_and_compressed`
in `tests/desktop-e2e/tests/human_chat.rs`, the facade and `ui-model`
over `ipc-client` at both ends. The closing conditions: (a) above; (b)
`tests/human-chat/tests/envelope_schema.rs` —
`the_schema_and_the_parser_give_every_frozen_vector_the_same_verdict` and
`what_this_crate_emits_validates_against_the_schema` — and
`human_chat.rs`'s `assert_captured_payloads_validate`, every payload a
daemon handed a client decoded and validated against
`human-chat/envelope.schema.json` with the four shapes each side must
have seen asserted present (direct and broadcast, plain and `;ce=br`),
and `check_schemas_are_tested.sh` with `FAMILIES=(ipc human-chat)`;
(c) the layering check passes, and `crates/human/ui-slint/Cargo.toml`
is the only member manifest that depends on `slint` (the root
`Cargo.toml` declares the pins in `[workspace.dependencies]`;
`transport-client`, `ui-model` and `client-api` name it only in the
comment that forbids it); (d) human-client-ui.md §13, one named test per
bullet in `crates/human/ui-model/tests/section_13.rs` — `s13_1` … `s13_8`
in the bullets' order — with the three carried as the gate foresaw: the
trust bullet (4) asserts the absence
(`s13_4_trust_mutation_has_no_stage_14_surface_and_no_intent_mutates_trust`;
`views.rs::no_link_and_no_trust_control_exists`) and goes to Stage 15,
the render-parity bullet (6) is one frozen shape at the model
(`s13_6_the_shared_model_renders_a_fixture_to_one_frozen_shape`), its
Android half to Stage 17 (§20), and the accessibility bullet (9) landed
with `ui-slint` — `the_tree_labels_message_route_and_connectivity_controls`,
`accepted_v2_never_reads_as_read_or_seen_in_the_tree`,
`every_action_element_has_a_default_action_giving_its_intent`,
`tab_reaches_the_composer_send_item_actions_and_the_notice` — against
Slint's own tree through the testing backend (what that does not reach is
below), its trust leg travelling with bullet (4) to Stage 15, there
being no trust control to label; restart survival by a store reopen:
`s13_7_pending_outbound_and_unread_inbound_survive_restart_and_read_unkept_and_terminal_do_not`
and `a_message_received_while_unfocused_is_still_unread_after_a_restart`,
the real process kill Stage 15's; P6 holds the keys and the rendered
English apart — `labels.rs::no_delivery_label_reads_as_read_seen_or_processed`,
`no_delivery_text_reads_as_read_seen_or_processed`, and the tree test
above; (e) `crates/human/transport-client/tests/facade.rs` against the
fake — pending (`a_send_with_no_session_is_committed_and_goes_out_when_one_opens`,
`after_a_restart_a_pending_row_is_reported_once_and_resent_under_its_id`),
accepted (`an_accepted_direct_message_arrives_committed_with_its_route_label`),
published (`a_broadcast_is_published_and_arrives_with_its_channel_and_publisher`),
the byte-identical retry (`an_unconfirmed_send_is_retried_under_the_stored_transport_id`),
degraded storage (`degraded_storage_refuses_a_send_and_releases_the_lease`,
`storage_failing_mid_session_releases_the_held_lease_and_a_recheck_restores_it`,
`a_degrade_returns_to_refused_and_never_leaves_closed`) — unread
and degraded storage again through the client half of RETENTION.md §9's
cases 1, 5 and 14 in `tests/human-retention/tests/client_half.rs`
(`case_1_client_the_transport_is_called_only_while_the_pending_copy_is_on_disk`,
`case_5_client_every_message_drain_hands_over_is_already_an_unread_row`,
`case_14_client_a_store_that_cannot_hold_unread_content_takes_no_lease`),
observed from a second SQLite connection — and read and kept, which the
facade does not own (agreed item 3: the store, reached through it,
owns `mark_read`, `keep` and `unkeep`), through the store-half cases
unchanged (`case_7_reading_without_keep_deletes_the_durable_copy`,
`case_8_keep_after_read_makes_the_message_durable_again`,
`case_10_removing_keep_deletes_the_durable_copy_immediately`) and
`ui-model`'s `s13_7` and `s13_8`; the `AcceptedV2` → unread-commit window is carried, not
closed (STATE.md "a bounded handoff window", RETENTION.md §4); (f) the
ledger holds no `stage-14` entry — nothing was added under the stage, so
the audit removes nothing — the status moves to
`stage-15-desktop-human-client` (the slug proposed with this record, the
arming its approval), `check_domain_fns_are_called.sh` passes with every
deadline ahead of stage 15, and `crates/human` stays outside its scope.

**The flip.** `contracts/schemas/human-chat/envelope` flips to `active`
(ADR-0049) with its manifest; the schemas README names it, and ADR-0050's
acceptance paragraph reads the status it had and when it changed
(A 2026-10-03). `endpoints/endpoint-config` is the one `approved`
contract left, as §16 (15) foresaw. The flip is the close's act on the
owner's word; the owner's arming of the pull request that lands this
text is the approval on record.

**Measured, and carried as limits.** The fake's limit stands as the
suites paragraph states it. From #166: the table bound counts body rows,
the header excluded (HUMAN-CHAT.md §Bounds, 256 render and 257 fall
back); quadratic coalescing measured 12.2× (#166's mutation check, as
its body reports) against the linearity test's 9× bound
(`every_pathological_shape_renders_in_linear_time`, `ALLOWED_RATIO`). From #167:
the outcome-unknown class is the contract's seven codes and sticky
across attempts (`problem.rs::exactly_the_post_dispatch_errors_may_have_reached`
enumerates them; `facade.rs::an_unreachable_or_lost_attempt_may_have_reached_and_never_goes_back`
drives one through the facade), closing the item owed on #167 above; the hand-over queue at a lease loss
is capped and an overflow announces `UnreadInStore`
(`a_snapshot_past_the_cap_is_kept_in_the_store_and_announced`). From
#169: one host's private address only; broadcast reliability — a plain
broadcast is re-sent until the gossip mesh carries one each way, then the
compressed one is sent once. From #170, told to rust-ui-dev and carried
to Stage 15 by name: the markdown subset is not drawn — a body shows its
source as literal text with no link element (option (b) of the agreed
surface); the windowing backend is undecided — `ui-slint` names `slint`
with `std` and `compat-1-2` only (276 packages, clean under `deny.toml`
apart from the Slint Royalty-free terms, admitted as per-crate exceptions
for eight crates), while the shipped desktop set (`backend-winit`,
`renderer-femtovg`, `accessibility`) is 555 packages and brings a BSL-1.0
licence (`arboard`, `clipboard-win`), RUSTSEC-2026-0192 (`ttf-parser`,
unmaintained) and `skia-bindings`' native build — the package counts
and the three findings are p2p-network-dev's measurement under
`deny.toml` as #170 and its closing message report them, the root
`Cargo.toml`'s Slint comment names the same three and `deny.toml`'s
the first two; none has a decision — the backend is a Stage 15 precondition, decided by
architect-cto on the owner's word before the first windowed code; the
Royalty-free licence's attribution duty; fontconfig is opened at run time
(`fontconfig-dlopen`, so CI builds without its headers) and a host
without the library runs with no system fonts and no error — the first
windowed app owes a startup check; the accessibility-tree tests read
Slint's own tree and do not reach a platform adapter exporting it (no
AccessKit until a backend is chosen), live-region announcement, contrast,
scaling, reduced motion or PeerId copy (no clipboard); the view's event
queue holds at most 4 × cap + 3 while the root drains
(`a_queue_drained_at_each_take_holds_at_most_four_times_the_cap_plus_three`)
under the root's drain contract on `take_events`. Person-facing copy: the
English defaults in `crates/human/ui-model/src/labels.rs` are development
placeholders, marked so in the table and the crate README (architect-cto's
ruling of 2026-10-02 on rust-ui-dev's question: the role that builds a
screen never authors its copy, and InterWeave has no role that does);
fabric-coordinator has taken a `language-culture` remit for InterWeave,
to land before Stage 15's copy work, the English holder the owner's
provisioning call; until it lands architect-cto reviews copy against
human-client-ui.md §5 and §12 and authors none — reviewed copy is a
Stage 15 precondition. Open with the owner, carried from §16 unchanged:
the pre-release bound after a flip, and whether the pre-release clause
names a pure schema relaxation (both decided 2026-10-07, ADR-0017 A
2026-10-07). The "Carried by name" paragraph above
stands as written, read with this block: `ui-slint` and the
accessibility-tree bullet did not stay carried — they landed in #170 —
and what travels to Stage 15 in their place is the tree test's reach.

## 18. Stage 15 — desktop human client

### Objective

Ship the first-party desktop human client: one executable that composes
Stage 14's crates over `ipc-client` against the shared daemon, holds the
`human` lease on the data socket and a separate admin connection for
settings (ADR-0040), keeps ADR-0044's retention in the client and
nowhere else, renders through the reference Slint views on a windowing
backend the owner has admitted, and re-runs the two-daemon HumanChatV2
proof as the shipped binary — with every required desktop E2E bullet
and every carried item mapped to a named test before the close.

### Activate

```text
apps/human-desktop
crates/human/app-core          (new: the headless application root)
```

Compose:

```text
human-core
human-store
transport-client
app-core
ui-model/ui-slint
ipc-client
```

The same executable may expose settings/admin UX, but the data
connection and admin connection remain separate IPC authority domains.

**Decided 2026-10-03 (architect-cto, on rust-ui-dev's questions
01a1002f-eee8 and 01a10030-d1f6, p2p-network-dev's 01a10030-b97d and
the measurements of the same day).** (1) The owner directed on
2026-10-03, as p2p-network-dev reported it (01a0fff0-6a55), that the
human-client line goes to `rust-ui-dev`. The batch owners below are
written as PROPOSED on that report — rust-ui-dev for the client's code
and `tests/desktop-e2e/tests/human_app/`, `common/` and `daemon.rs`
staying p2p-network-dev's — and become the owners on record only on the
owner's word in the tree or in a message to architect-cto (§19 (1)
states the same rule); until then "(rust-ui-dev)" below reads
"(proposed: rust-ui-dev)". (2) `crates/human/app-core` is
the headless root — the Command/Update protocol, the facade side and the
model side wired — with no tokio, no Slint, no platform code and no
`rusqlite` directly; `ViewEvent` is `ui-model`'s vocabulary (the layout
document's rule). (3) The store and its single-instance lock live under
`ProfilePaths::human_dir()`, `<state_dir>/human`, never among the
daemon's files; `profile-config` supplies the path and refuses an
`identity.key_file` inside it or climbing with `..` (the check landed
with batch 2 lexical, A 2026-10-03; judged on disk with links followed
since A 2026-10-05, 9256936d — plan §16 (13), `configuration.md`,
`config.schema.yaml`).
(4) Recovery mode in this stage is a blocking screen with no session and
no lease, the path shown, Quit and Retry, the file never touched;
read-only open and export are carried (STATE.md §Migrations). (5) The
read-pair record is STATE.md's `read_pairs(origin, app_message_id, at)`,
shape-guarded, 4096 rows, written on mark-read and on unkeep, same-id
re-sends suppressed; it joins the owner's privacy review (RETENTION.md
§5). (6) Keep after Unkeep is allowed within the session — `unkeep`
returns the session copy so `keep` replays the exact transition — and
gone across a restart; a store-half case is added beside RETENTION.md
§9's cases 8 and 10 without renumbering them. (7) The accessibility
bullet on a real adapter runs under AT-SPI with Xvfb and dbus in CI if
devex-tooling can host it; otherwise a release-test record counts only
as a limit this record names. Seeding `pending_outbound` before start
satisfies the send half of "the shipped binary re-runs the proof"; the
receive half is observed from the receiving binary, never from its store
alone. (8) `--profile` is required, as for the daemon; the endpoint and
the channels come from the profile's configuration, never from the UI
(ADR-0032). (9) No daemon serving the profile is shown as guidance;
any launch action stays carried and is the owner's with packaging.
(10) `tests/desktop-e2e`'s `Cargo.toml` is shared: a dev-dependency is
added in the adding lane's own PR, the other lane named in its body.
(11) No new-conversation-by-PeerId flow in this stage; conversations
exist from traffic. (12) On a non-Unix target the app builds to a stub
that says the platform is unsupported, until the named pipe lands.
(13) `DataSessionPort::ready()`, `ServerState` and `PeerPathChanged` as
session notices, `peer.path_changed` in IPC 2.1 and `admin.trust` with
`admin.trust.list`/`admin.trust.set` are LOCAL-CLIENT.md's and
LOCAL-IPC.md's texts of A 2026-10-03 (ADR-0037 A 2026-10-03); their
schemas and mirrors land `approved` with p2p-network-dev's R1 and R2
batches and flip `active` at this stage's close. (14) The windowing
backend: rust-ui-dev measured (2026-10-03, a scratch copy of 4489ee24)
that no Slint winit backend resolves in the lockfile — Slint's winit
backend reaches `js-sys ~0.3.100` through a wasm-only renderer
dependency while `libp2p-swarm 0.48.0` pins `wasm-bindgen-futures
=0.4.58` → `js-sys =0.3.85` (the root `Cargo.toml` records the same pin,
#109); both sides are wasm-only and inert here (§17's closing record counted
the shipped set at 555 packages under `cargo deny`; that count and this
resolver conflict are two measurements of the same set, and the record
does not say how the first resolved — the vendoring PR states the
lockfile it ends on). The way out is DECIDED, architect-cto's
as every vendoring has been: ADR-0054 vendors `wasm-bindgen-futures`
0.4.58 under `third_party/` with its three exact pins relaxed — eleven
files from the tarball plus the patch, compiled on no built target, a
3-line diff — chosen on
p2p-network-dev's measurement (01a10051-f0b7) over vendoring
`libp2p-swarm` (13,258 lines of the network core for the same effect);
a second workspace is refused. The vendoring is p2p-network-dev's, in
the PR before batch 4. With the pin lifted the candidates are winit with `renderer-software` (460
Linux packages, no GL, no C++), `renderer-femtovg` (469, GL) or
`renderer-skia` (523, a C++ or prebuilt build), all with the same
AT-SPI adapter and the same `cargo deny` delta. architect-cto's
recommendation to the owner is `renderer-software`, and on the delta:
extend the Slint Royalty-free exceptions to the new `i-slint` crates
(the 2026-10-01 decision, per crate); ignore RUSTSEC-2026-0192
(`ttf-parser`, unmaintained, reached only through Slint's font stack)
with the reason written and the next Slint bump as the revisit; admit
no BSL-1.0 — the two crates carrying it are Windows-only through
`arboard`, so the dependency-policy graph is restricted to the Linux
targets built until the named-pipe binding brings Windows, when BSL-1.0
is decided on its own. **The owner decided on 2026-10-04, in session, all four: the
windowing backend is winit with `renderer-software` and the
accessibility adapter; the new `i-slint` crates it brings are admitted
under the Slint Royalty-free 2.0 licence, per crate, as the eight
already are; RUSTSEC-2026-0192 (`ttf-parser`, unmaintained, reached only
through Slint's font stack) is ignored in `deny.toml` with that reason
written and the next Slint bump as the revisit; and BSL-1.0 is not
admitted — the dependency-policy graph is restricted to the Linux
targets this repository builds, so the two Windows-only crates
(`clipboard-win`, `error-code`, reached through `arboard`) fall outside
it, and BSL-1.0 is decided on its own when the Windows binding comes. Batch 4 starts once ADR-0054's vendoring is on `main`;
the `deny.toml` edits land in batch 4 citing this paragraph. ADR-0054
reads accepted on the owner's arming of the pull request that lands this
record.**

A 2026-12-24 to (14), the Slint bump: the graph the owner ruled on
moved from Slint 1.18.1 to 1.19.1 on the owner's word of 2026-12-22
("bump slint"), built by rust-ui-dev (j449, 3f051a17e on #968, the pull
request that lands this paragraph), the six exact pins together. The
four choices of 2026-10-04 stand on the new graph, none re-decided. The
backend is still winit with `renderer-software` and the accessibility
adapter: `Cargo.toml`'s Slint features are the ones it had, but for the
compiler's `std` feature, which 1.19.1 gates its modules behind. No
licence term is new: `deny.toml`'s licence table is untouched (its diff
read, which changes the advisory ignores' comments and reasons only),
and `cargo deny` is green at 478e9acf6 (rust-ui-dev's run, not repeated
by architect-cto). The revisit RUSTSEC-2026-0192 named was made:
`ttf-parser` is still reached only through winit's Wayland decorations
at Slint 1.19.1 and winit 0.30.13, so the ignore stays, with the next
Slint or winit bump as its revisit again; the later ignores that
`deny.toml` ties to a Slint bump were re-read the same day
(2026-12-23), and each crate is still reached at 1.19.1. BSL-1.0 is
still admitted nowhere. The lock ends on `accesskit_winit` 0.34.3,
`accesskit_unix` 0.24.2 and `accesskit_atspi_common` 0.21.2, and on
Skia 0.157.0 for Android, its prebuilt pin renewed. Two things the
bump brings to this section are recorded where they were carried: the
AT-SPI state of a disabled control, and acceptance 24's focus clause
(both under "Found after the close" below). Not taken with it: Slint's
edition 1.19 language behaviour, since the views set no edition and
keep 1.18's (rust-ui-dev's choice inside the bump, not overruled; a
migration of its own). Not read at this bump: whether 1.19.1 offers a
styled-text constructor that takes a tree, so (15)'s inline-styling
carry stands until it is read. Not measured: anything on a phone —
§20's Android records that name 1.18.1 stand as measured on it, and
1.19.1 has run on no device.

(15) Added 2026-10-04 (architect-cto's ruling to rust-ui-dev on the body-drawing batch): the drawn body is rendered from `chat-protocol`'s own block tree; no second markdown parser enters the graph (Slint's `StyledText::from_markdown` refused); each link is a separate focusable control naming its full destination, never cut (since HUMAN-CHAT.md's Bounds amendment of 2026-11-04 (ii), a link whose control's label as shown would pass the drawn-body cluster figure has no control at all and is drawn inert, the whole in the source); a show-source toggle shows the body as received (since HUMAN-CHAT.md's Bounds amendment of 2026-11-04, cut past its figures like the drawn body, the whole read in the reader); inline styling is carried until Slint offers a styled-text constructor that takes a tree, not markdown — the styling the parser already carries stays in the tree, drawn plain until then.

### Preconditions

Each is met by a test or check that records it, in the shape §15 set.

- **P0 — the record.** This section and the contract texts of (13) on
  `main`; the status reads `stage-15-desktop-human-client`
  (`check_stage_status.sh`).
- **P1 — the headless root is layered.** `app-core` joins
  `check_human_layering.sh`'s guarded list (devex-tooling supplies the
  growth): nothing under `crates/transport/*`, no `libp2p*`, no `slint*`,
  no `tokio` in its normal and build graphs; and no `rusqlite` as a
  direct dependency — decision (2)'s reading, A 2026-10-04: `app-core`
  depends on `human-store` and reaches SQLite only through it and the
  facade, so `rusqlite` is in its transitive graph by design, and the
  guard refuses it only when `app-core`'s own manifest names it
  (devex-tooling's 01a10612-4ada; a transitive walk failed on `main` at
  51fb1a2e, the direct check passes).
- **P2 — the store path is the profile's.** `ProfilePaths::human_dir()`
  exists with a test that a key file inside it is refused
  (p2p-network-dev's contributor branch for batch 2).
- **P3 — the backend is admitted before it is built.** The owner's word
  on (14) — renderer, licence terms, advisory — is in this section;
  ADR-0054's
  vendoring has landed with `check_vendored_advisories.sh` naming the
  crate; `cargo deny` is green with the delta as decided
  (`check_dependencies.sh`).
- **P4 — the contracts of (13) have their mirrors.** R1 (`ready()`,
  `ServerState`, `PeerPathChanged`, `peer.path_changed`, and the
  `server_state` frame gated on `events` in ipc-server's connection
  writer, LOCAL-IPC.md A 2026-10-04) and R2
  (`admin.trust.*`) land with schema-agreement tests and the conformance
  items of LOCAL-CLIENT.md §7 (9) and (10) before the batches that
  consume them (B8, B9).
- **P5 — person-facing copy.** The `language-culture` remit exists
  (#173); until a holder for English is provisioned, batch 8's
  placeholders stand and architect-cto reviews copy against
  human-client-ui.md §5 and §12 — the stage does not close on
  unreviewed copy (§17's closing record).
- **P6 — every carry has a place.** Every item in the two carry
  paragraphs below (from §16 and §17) appears either in a batch of this
  section or in its "Carried on" paragraph — checkable by reading this
  section today; the stage does not close with an item in neither, and
  the closing record says where each went.

### Implement in order (owner in brackets; a Stage 15 owner is proposed, see (1))

1. the record: this section, the contract texts of (13), STATE.md and
   RETENTION.md for (3)–(5), the layout for (2), the key-file documents
   (architect-cto; this PR);
2. B1 `app-core` and the model and facade fixes it needs; `ViewEvent`
   moves to `ui-model`; the session-scoped re-keep of (6) — `unkeep`
   returns the session copy, the store-half case beside RETENTION.md
   §9's 8 and 10 (rust-ui-dev);
3. B2 `apps/human-desktop` with no renderer: `--profile`, the data and
   admin connections, the facade on its own runtime, the root draining
   `ui-slint`'s event queue at each `take_events` (§17's drain
   contract), recovery mode's screen as a state, the non-Unix stub;
   `human_dir()` and the key-file refusal (p2p-network-dev's contributor
   branch, folded) (rust-ui-dev);
4. B3 `human-store` v7: `read_pairs` and the shape guard (rust-ui-dev);
5. B4 the windowing backend as the owner admits it, ADR-0054's
   vendoring landed first (p2p-network-dev the patch and
   `third_party/`; rust-ui-dev the backend), with §17's carries that
   need a window: the fontconfig startup check (a host without the
   library runs with no fonts and no error today), the markdown subset
   drawn with activation-only links where batch 8 showed literal
   source, and a PeerId copied in its exact canonical form
   (human-client-ui.md §11, through `arboard`) (rust-ui-dev). The Slint
   Royalty-free attribution duty is NOT this batch's (A 2026-10-04, on
   rust-ui-dev's 01a10613-1855): the licence is met either by the
   `AboutSlint` widget in an About screen or by the attribution badge
   on the public page the binaries are downloaded from; the widget
   draws an embedded SVG and needs a Slint image feature our graph does
   not carry — a graph change on the graph the owner ruled on in (14) —
   so the badge is the form, a Stage 19 packaging duty (§22), and the
   duty attaches where the binaries are distributed. If no public
   download page exists when the first binary ships, the widget route
   returns with its image-feature delta measured under `cargo deny`
   first, as a (14) amendment;
6. B5–B7 the required desktop E2E below, one named test per bullet in
   `tests/desktop-e2e/tests/human_app/`, the two-daemon proof re-run by
   the shipped binary (rust-ui-dev);
7. B8 `ServerState` and `PeerPathChanged` surfaced to the model and the
   views, on R1 (p2p-network-dev R1 first; rust-ui-dev);
8. B9 trust: the settings surface over `admin.trust.*`, on R2 — whose
   revoking `set` drops the peer's cached directory, giving
   `DirectoryCache::forget` its production caller and clearing the
   ledger's one `stage-15` row (§16's carry, LOCAL-IPC.md) — and
   human-client-ui.md §13's trust-mutation bullet with its exact target
   PeerId; the reviewed copy, or the record of why it is not yet
   (p2p-network-dev R2 first; rust-ui-dev; language-culture);
9. the close: ledger audit, the flips of (13)'s schemas, the closing
   record (architect-cto).

### Required desktop E2E

Each bullet is one named test in `tests/desktop-e2e/tests/human_app/`,
against two daemons started by `common/mod.rs`'s harness, the client the
shipped binary:

- human + Claude can share one daemon PeerId under different EndpointIds;
- exact direct routing; no duplicate fan-out;
- unread persistence;
- read-unkept evaporation;
- receiver Keep persistence;
- pending outbox survives restart and disappears at transport terminal state;
- daemon restart/reconnect;
- admin/data socket separation;
- storage failure disables human endpoint/local channel delivery rather than accepting unread content unsafely;
- the real process kill: pending outbound and unread inbound survive it,
  read-unkept and transport-terminal do not (§17's carry);
- a read-and-not-kept message re-sent after a restart does not reappear
  as unread (`read_pairs`);
- the trust-mutation bullet of human-client-ui.md §13: the exact target
  PeerId is shown, and the mutation reaches the daemon only over the
  admin socket;
- the accessibility bullet of §13 on a real platform adapter: the labels
  and actions for message, route, trust and connectivity controls read
  back through AT-SPI (Xvfb and dbus in CI if devex-tooling hosts it;
  otherwise the release-test record the closing record names as a
  limit, decision (7)) — §17 carried the reach of the toolkit-tree
  tests here.

### Exit gate

**This stage does not close until:** (a) every bullet above, save the
accessibility bullet under (d), has its named test green; (b) the shipped binary has re-run the two-daemon
HumanChatV2 proof, direct and broadcast, plain and compressed, the send
half seeded or driven, the receive half observed from the receiving
binary; (c) the human layering check holds with `app-core` guarded, and
`cargo deny` is green with the delta the owner decided; (d) the
accessibility bullet ran on a real adapter, or the closing record names
the release-test record as a limit; (e) (13)'s schemas flip `active`
with their mirrors and the coverage check covering them; (f) the ledger
holds no `stage-15` entry (`DirectoryCache::forget` is this stage's, by
§16's carry), and the status moves to the lowest open stage — Stage 16
if it is still open, else the next.

**Met (2026-10-06; the closing record).** Stage 15 closed on the owner's
word of 2026-10-06 — given on the arming of the pull request that lands
this record, which is its approval on record, as Stage 14's was — on the
record (#175, with ADR-0054 accepted on its arming and ADR-0037 A
2026-10-03), Stage 16 opened beside it by record (#174, 2026-10-03), and
the batches merged in the order above: B1 (#176: `app-core`, `ViewEvent`
to `ui-model`, the session-scoped re-keep), B2+B3 (#178: the desktop app
up to the window, `human-store` v7's `read_pairs`, the key-file refusal
from p2p-network-dev's contributor branch), B4 (#181: winit, the software
renderer and the accessibility backend, after ADR-0054's vendoring in
#179), B5 (#183: the desktop E2E without a person, the shipped client
against real daemons), B6+B7 (#187: the markdown subset drawn from the
client's own block tree, one announcement, the read/Keep/accessibility
E2E over AT-SPI), B8 (#191: `ServerState` drives connectivity, a peer's
path change the route indicator, on R1a #180 and R1b #184), B9 (#200:
the trust settings over `admin.trust.*` with the exact PeerId over the
admin socket only, on R2 #186 and #190), the external review's fixes
(#192: the key file judged on disk, the key directory's owner, the
selected minor checked), the E2E load fixes (#196), and the contract
texts after R2 (#189) — the `rust-ui-dev` lane for the batches,
`p2p-network-dev`'s for R1, R2 and the substrate. The exit gate: (a)
every bullet of the required desktop E2E has its named test in
`tests/desktop-e2e/tests/human_app/` —
`human_and_claude_share_one_peer_id_under_different_endpoint_ids`,
`direct_messages_route_to_exactly_one_endpoint_with_no_fan_out`,
`unread_inbound_persists_across_a_restart_of_the_client`,
`a_message_read_and_not_kept_leaves_the_store`,
`a_message_kept_after_reading_stays_across_a_restart`,
`a_pending_send_survives_a_restart_and_leaves_the_store_once_accepted`,
`the_client_takes_its_lease_again_after_its_daemon_restarts_and_receives`,
`the_client_keeps_data_and_admin_apart_on_their_own_sockets`,
`a_full_store_gives_up_the_endpoint_rather_than_accept_unread_content`,
`a_process_kill_keeps_pending_outbound_and_unread_inbound_and_not_a_terminal_send`,
`a_read_message_re_sent_after_a_restart_does_not_come_back_unread`,
`a_trust_removal_shows_the_exact_peer_id_and_reaches_the_daemon_only_over_admin`
(exact PeerId over AT-SPI; the admin socket tapped, the data socket
carrying no mutation) — green in CI at the close; (b)
`the_shipped_binary_carries_human_chat_direct_and_broadcast_plain_and_compressed`
in `chat.rs`: two shipped binaries, direct and broadcast, plain and
`;ce=br`, both ways, the receive half observed in the receiving binary's
store; (c) `check_human_layering.sh` holds with `app-core` guarded (67
runtime dependencies walked at the close) and `cargo deny` is green with
the delta the owner decided in (14) — the Slint Royalty-free 2.0
exceptions, RUSTSEC-2026-0192 ignored with its reason and the next Slint or winit bump as the revisit, BSL-1.0 admitted nowhere; (d) the accessibility
bullet ran on a real adapter —
`the_tree_read_over_atspi_labels_message_route_and_connectivity_controls`,
AT-SPI under Xvfb in CI (devex-tooling's `with_display.sh`, #188), the
trust leg included — so no release-test record is named as a limit; (e)
(13)'s four schemas — `ipc/trust-list-params`, `ipc/trust-list`,
`ipc/trust-set-params`, `ipc/path-changed` — flipped `active` in the
pull request that lands this record, their mirrors in
`schema_agreement.rs` and `check_schemas_are_tested.sh` covering the `ipc` and `human-chat` families (30 schemas named, 29 of them `ipc`); (f) the ledger holds no `stage-15`
entry — `DirectoryCache::forget`'s production caller is the `SetTrust`
arm of the libp2p runtime's commands (B9 through R2) — and the status
moves to `stage-16-claude-code-channel`, Stage 16 being the lowest open
stage.

**Measured, and carried as limits.** A real relayed path reaching the
route indicator was not proved at the close: the desktop harness had no
relay pair, so the indicator was read over AT-SPI and inspected in the
rendered window with a scripted relayed path only. Met 2026-10-10 by
#245 (Stage 17's desktop relay pair): `tests/desktop-e2e/tests/relayed_path.rs::a_direct_message_crosses_a_real_circuit_both_ways_beside_a_direct_control`
and `human_chat.rs::a_relayed_peer_reads_relayed_through_the_client_beside_a_direct_control`
prove the relayed route begin and the relayed reconnect live between
two daemons through a bare-Swarm relay carrying the production
relay-server field, read at the presentation model that drives the
indicator (not the rendered view, not AT-SPI) — one host, loopback, no
NAT, no daemon as the relay;
§20 gate (c)'s relayed row (Android↔desktop) stays open, this being its
desktop groundwork. Windows and macOS were not built
(12). The copy is placeholder: read by architect-cto against
human-client-ui.md's vocabulary (§3, §5, §8, §11, §12, §13) and not yet
finalised by language-culture, since English has no holder — the first
English holder reads every `UiText` once. The trust allowlist change is
a runtime overlay lost on restart (ADR-0028), said in the copy;
persistence stays the owner's. (Decided 2026-10-07: the owner chose
persistence — ADR-0028 A 2026-10-07, a persisted overlay in the state
directory, served as the 2.3 trust row — built on #215 with the copy
reworded to "stays until you change it again" and two source labels;
this sentence records the close as it stood.) The "human lease never became held"
timeout B5 first saw was never reproduced (rust-ui-dev's report at the close, 2026-10-06: 288 runs under load; #196's commits record 48); the session-timing log (#191) is in the binary for the next occurrence.
LOCAL-CLIENT.md item 10's end-of-route clause is proved by the
in-process tests only, not by the shared suite the IPC adapter runs
(p2p-network-dev's gap, named on #190). The carries of the paragraph
above stand where it sends them: the Windows binding and BSL-1.0 to
Stage 18 (§21); the Slint badge and client autostart to Stage 19 (§22);
the accessibility reach and the Android PeerId copy to Stage 17 (§20);
persistence of `admin.*` changes, the diagnostics-client configuration
and discovery administration, and the CPU cost of software rendering to
the owner; the `PeerUnreachable` split and the fake's migration to
p2p-network-dev's next transport PR; a standalone forget-directory
command, endpoint narrowing and a new conversation by PeerId (11) to a
later stage's record; inline styling to the next Slint bump.

Carried here from Stage 13 (§16): the Windows named-pipe binding, its ACL model and peer identity; ADR-0032's trust and discovery/bootstrap administration methods; persisting admin endpoint changes; the data-socket diagnostics-client configuration; `DirectoryCache::forget`; client autostart of the daemon.

Carried here from Stage 14 (§17): the shipped binary re-running the two-daemon HumanChatV2 proof; the real process-kill restart case; the trust read and human-client-ui.md §13's trust-mutation bullet, with the trust administration above; the `server_state` surfacing as a `SessionEvent::Local` variant (a LOCAL-CLIENT.md amendment and the in-process binding) and the per-peer path event on the local-client surface (a LOCAL-IPC.md and LOCAL-CLIENT.md amendment); the reach of `ui-slint`'s accessibility-tree tests (they read Slint's own tree through the testing backend: a platform adapter exporting it, live-region announcement, contrast, scaling, reduced motion and PeerId copy are unproved — §17's closing record); the ipc-server fake's migration to `tests/local-client-fake`; a read-pair record for the after-restart duplicate — bounded, content-free (origin, `app_message_id`) pairs, which RETENTION.md §5 already allows "for bounded duplicate suppression", so that a late re-send of a message read and not kept does not reappear as unread after a restart (human-store schema work within the contract; raised on #168, A 2026-10-02); drawing the markdown subset with activation-only links (a body shows its source as literal text since #170); the Slint Royalty-free licence's attribution duty; the fontconfig startup check (fonts are opened at run time and a host without the library runs with none, silently); the `PeerUnreachable` split into a pre-dispatch code and an outcome-unknown one, and the local and remote halves of the shared refusal codes (TRANSPORT.md §Error model, Dispatch state, A 2026-10-02 — vocabulary changes on an active contract, p2p-network-dev's substrate); the root's drain contract — the composition root drains `ui-slint`'s event queue at each `take_events`, the 4 × cap + 3 bound holding only under it; human-client-ui.md §13 bullet 9's trust leg, which travels with the trust-mutation bullet above (no trust control exists to label until the trust administration does).

Carried on from this record's decisions and from the two paragraphs
above, by name: recovery mode's read-only open and export (4), and —
found on #318's review, 2026-10-20 — clause (4)'s blocking screen
itself: this record counted it as delivered, while the shipped root
(196352d7, batch 2) maps `Opened::Blocked` to an exit class with a
stderr line and no window, so a client started from a launcher shows
nothing; the same holds for the profile a newer build marked (78,
ADR-0028 A 2026-10-20), the window already open (75), the state
directory not private (77) and the lock or the store that cannot be
opened now (74, `EX_IOERR`); an unsupported platform (69,
`EX_UNAVAILABLE`) gets no screen, since a person cannot act on it
(rust-ui-dev-02's correction of the record, 2026-10-20). Decided
2026-10-20 (architect-cto, DECISION 01a15a5f, on rust-ui-dev-02's
question): one screen for every start-up refusal a person can act on —
the reason as a person can act on it, the path, Close always, Retry on
the recovery case (re-running the open, the file never touched); the
already-open case raises the existing window where the platform lets a
second process ask for it, else the same screen; exit classes and
stderr lines stay for the terminal and the journal; no session, no
lease, nothing written; keyboard and screen reader per
human-client-ui.md §13, the words language-culture-en's. Built by
rust-ui-dev-02 (j31) beside Stage 19, whose §22 rows cite it; the
"delivered" of this record is corrected here rather than in §22
because the debt is this stage's. The
`PeerUnreachable` split and the local/remote halves of the shared
refusal codes (TRANSPORT.md A 2026-10-02 — p2p-network-dev's substrate,
outside this stage's batches, landed when its next transport PR comes);
the ipc-server fake's migration to `tests/local-client-fake`
(p2p-network-dev's, with the fake's next change); the data-socket
diagnostics-client configuration and discovery/bootstrap administration
(§16's carries; no method in 2.1 — owner-level, with ADR-0032's
revisit); a standalone administrative "forget this peer's directory"
command (B9 reaches `DirectoryCache::forget` only through a trust
revocation); endpoint narrowing (`EndpointTrustPolicy`) through
administration; a new conversation by PeerId, with the
contacts UX and the owner's privacy review (11 — ADR-0059's work since
2026-10-21, carried under §29 and met at its close, 2026-10-25, the
review answered at its (d)); client autostart of
the daemon, the owner's with packaging (9); the persistence of
`admin.trust.*` and `admin.endpoints.*` changes beyond the runtime
overlay (ADR-0028, the owner's); the Windows binding behind the
non-Unix stub (12, §16's named pipe); BSL-1.0, decided when Windows is
built (14); the CPU cost of software rendering, the owner's choice, measured at B4;
the Slint Royalty-free attribution duty, the badge on the download page
at Stage 19 (§22; batch 4's note above says why not the widget); of the
accessibility-tree reach §17 carried, what the adapter bullet does not
reach — live-region announcement, contrast, scaling and reduced motion —
to Stage 17 (§20), with the Android render-parity bullet that already
sits there; PeerId copy is not carried: the decided backend brings
`arboard` into the Linux graph, so batch 4 proves a PeerId copies in its
exact canonical form (human-client-ui.md §11) on the desktop, and
Stage 17 proves it on Android. Added 2026-10-04: inline styling in drawn bodies, which waits for a Slint styled-text constructor that takes a tree, not markdown (§18 (15)) — carried with the next Slint bump, the revisit (14) already names. Carried to Stage 17 (§20): the audit sink for an embedded host.

Found after the close, from ux-designer's run of the message-swipe
design's acceptance 24 on the desktop (2026-12-14, OBSERVATION 01a274ab,
finding F2; rust-ui-dev-01's REQUEST 01a275c3-c375 and architect-cto's
DECISION 01a275c4-c607 of the same day): the mouse wheel scrolling the
focused message row out of view dropped the keyboard focus, so the next
Tab started at the page's first control. The cause is the toolkit's,
not the client's, and architect-cto read it in the pinned source:
i-slint-core 1.18.1's `window.rs` takes the focus from a focused item
that fails `is_visible()` at the start of each pointer event, the wheel
included, and of each key event, and a row clipped by its Flickable
fails that test, while the same file's Tab navigation accepts
`is_visible_or_clipped_by_flickable()`; the row's element stayed alive
and listed. Ruled 2026-12-14 (architect-cto): the vendored patch of
i-slint-core that would make both sites use the second test is
DEFERRED, not refused, on one thing nobody had measured and on the
patch's weight. The source's comment gives the drop's purpose as tearing input methods
down, so the patch would leave a focused text field scrolled out of any
list or form with its focus, and on Android with its soft keyboard and
input connection, which was not measured on a phone or on the desktop. And
the toolkit's core, pinned exactly with its sibling i-slint-* crates,
is a tree of another weight than the three under `third_party/`,
re-patched at each Slint bump, against one bullet on one path. The
licence is not a ground: the DECISION named it as unread, and §20's
record of 2026-10-18 had already answered it (the Slint Royalty-free
2.0 licence grants a modified copy under the attribution duty already
owed, so a patched Slint crate lands vendored in the
ADR-0051/0053/0054 shape, by an ADR of its own). The
design is not changed to fit the defect: the swipe design's §6 ("A
control scrolled out of view has not left the page, and stays the
anchor") and acceptance 24 stand as written, and re-focusing the row
after each event stays rejected, because it undoes the person's scroll.
So the bullet is CARRIED to the owner's release gate, by name, as not
met and toolkit-limited: **acceptance 24's "a scrolled-out anchor has
not left", its clause that focus is still on the row the wheel scrolled
out of view**; in the run of 2026-12-14 focus did not stay on that row,
and the next Tab started at the page's first control. ADR-0039's
accessibility revisit trigger is not ruled on here: it reads on what
fails a release criterion, so it is the owner's to fire at that gate,
if the clause is held a release criterion and is still unmet. The
bullet's other clauses (the snackbar still
shown after 10 s, the list not scrolled back by the app) are not
carried by this record and are the run's to state. As this record was
written the test of the carried clause was on main, ignored
(`crates/human/ui-slint/tests/snack_wait.rs`,
`the_wheel_scrolling_the_focused_row_out_leaves_focus_on_it`, d1de4b4a0
on #920), ready to be un-ignored, and it has been un-ignored since (the
Met paragraph below); its ignore reason and comment,
written before this ruling as a decision for the designer and on the
span's rule, were reworded to this record by rust-ui-dev (45d4ac75e).
The deferral ends, and architect-cto
rules again, when one of these is known: upstream's answer (a fix in a
release, or a refusal; filing it is rust-ui-dev's and waits for the
owner's word, being outward); the input-method measurement above,
which needs the patch built locally and not merged; or the owner asking for the bullet
before a release.

Met 2026-12-23 by the Slint bump ((14)'s amendment of 2026-12-24; #968,
the pull request that lands this paragraph), which is the first of
those three in substance, a fix in a release: i-slint-core 1.19.1 asks
`is_visible_or_clipped_by_flickable` on its pointer path and on its key
path (rust-ui-dev's reading of the 1.19.1 source; architect-cto has not
read it), and `the_wheel_scrolling_the_focused_row_out_leaves_focus_on_it`
passes on it unpatched and is un-ignored (776bb0bf2), so it runs with
the workspace tests. The carried clause is no longer toolkit-limited
and leaves the release gate's list as met by that test; the deferred
patch is closed as not needed, with no ADR and nothing vendored. Not
shown by this: ux-designer's own run of acceptance 24 on a 1.19.1
build (the run of 2026-12-14 was on 1.18.1); and what the deferral
asked of the patch, now asked of the release — a focused text field
scrolled out of view keeps its focus on 1.19.1, and whether its input
method, on Android its soft keyboard and input connection, stays up
with it is measured on neither the desktop nor a phone.

Found after the close, from rust-ui-dev's desktop case for the
add-a-peer design's held controls (2026-12-22, OBSERVATION
01a29e05-2dde; architect-cto's DECISION of the same day): on Linux a
control the client marks disabled was reported over AT-SPI with the
Enabled and Sensitive states, as a usable one is, so a screen reader
was told of a held or disabled button only by what words the screen
gave it, where it gave any. The
cause is the toolkit's adapter, not the client's, and architect-cto
read it in the pinned source: `accesskit_atspi_common` 0.19.1's state
mapping withheld the two states only from a disabled node whose role
`accesskit_consumer` 0.38.0 lists as supporting read-only (text
inputs, check box, radio, slider, switch and the like), giving it
ReadOnly in their place, and a button's role is not in that list;
Slint 1.18.1's winit backend did pass the disabled flag down. Upstream
has fixed it: `accesskit_atspi_common` 0.21.0 (2026-09-25, its
changelog's "Expose non-disabled nodes as enabled and sensitive on
Unix") gives the two states to no disabled node, whatever its role,
and 0.21.2 reads the same; 0.20.0 does not carry the fix. That release
is not reachable under the pinned toolkit: 0.21 needs `accesskit` 0.25,
and Slint 1.18.1's winit backend requires `accesskit` 0.24 and
`accesskit_winit` 0.33, while Slint 1.19.1's requires 0.25 and 0.34,
whose newest release names `accesskit_unix` 0.24.2 and through it
`accesskit_atspi_common` 0.21.2 (manifests read; no build of the bump
was run). Ruled 2026-12-22 (architect-cto): the fix is CARRIED BY THE
SLINT BUMP, the revisit (14) already names; no upstream report is
owed, and no vendored copy of the adapter is made. ADR-0051's route is
for what no registry release would give, and a release gives this one,
so a fourth tree under `third_party/` with its ADR, its provenance
rows and its advisory check would be bought against a dependency
update. A changed role is refused as well: a button declared a menu
item check box to borrow the read-only branch would tell a screen
reader a role the control does not have. The design is not changed to
fit the defect: the add-a-peer design's rows that ask for that state
over AT-SPI stand as written, and are CARRIED to the owner's release
gate, by name, as not met on Linux and toolkit-limited, until the bump
lands: **§8 item 10's held Add, Scan and Open or Paste an image "read
as unavailable (AT-SPI)"; the focus table's row of a menu opened
while a change awaits its answer, its Remove read "unavailable" by a
screen reader on the desktop; the focus table's row of a
snackbar's Undo or Try again pressed while a change awaits its
answer, its action read as unavailable over the desktop's AT-SPI; and
the contact-cards design's §9 item 1 row of a snackbar's Undo reached
while Make default, Turn off, Turn on or an Undo of one runs, its Undo
read as unavailable by a screen reader on the desktop**. These four
are every row of the designs that asks the desktop's screen reader,
AT-SPI on Linux, for this state (the first three were the count as the
ruling was written; the fourth came with the row itself, #962, which
writes the Linux exception into it);
the identity screens' disabled Continue is not among them, since the
desktop client does not show those screens (the identity design
records its desktop screen-reader check of R2's letter keys as
blocked on that). What
tells the state meanwhile is not the same on every held control:
Remove's label reads `RemoveWaiting`; the add page's held controls
keep their own labels, and the page's `AddWaitingOther` line says the
wait; a snackbar's held Undo or Try again is given words by the
designs in its accessible name, and none in visible text, where
dimming alone marks it: add-a-peer's `SnackActionUnderWay` while its
own change is under way and `SnackActionWaitingOther` while another
change holds it, and contact-cards' `IdentityUndoWaiting` for its held
Undo (#962; as the ruling was written the designs had no words for
that hold). No build has those names yet: none of the three is in
`crates/` on main (read 2026-12-22), and each design row records its
view test as rust-ui-dev's to add, so until they are built a screen
reader is still told nothing of that hold. A press on any of them is
refused, which the case proves for
the ones it reaches. As this was written the case pinned what the
adapter reported on Slint 1.18.1
(`tests/desktop-e2e/tests/human_app/peers_held.rs`,
`read_usable_though_held`, 3ded55574 on rust-ui-dev's branch, not then
on main), so that the bump would fail it and whoever landed the bump
would turn it to assert the state's absence, which the Met paragraph
below records as done. The bump carries the
fix only if its lock reaches `accesskit_atspi_common` 0.21.0 or later:
Slint 1.19.1 accepts any `accesskit_winit` 0.34, and an early one
names `accesskit_unix` 0.23.0 and through it 0.20.0, which lacks the
fix. How the versions were read: the 0.19.1 and 0.38.0 sources from
the lock's registry copy, and the 0.20.0, 0.21.0 and 0.21.2 sources
with 0.21.2's changelog from the registry's tarballs. Not measured: a
screen reader's own speech, and the Windows and macOS adapters. The
carry ends when the bump is on main and the case reads the state
absent; architect-cto rules again, on a vendored `accesskit_atspi_common`
0.19.1 with the 0.21.0 hunk under ADR-0051's route and an ADR of its
own, if the bump's measurement shows it cannot land, or if the owner
asks for the rows before a release that still ships Slint 1.18.1.

Met 2026-12-23 by the Slint bump ((14)'s amendment of 2026-12-24;
rust-ui-dev's j449 on #968, the pull request that lands this
paragraph): the lock reaches `accesskit_atspi_common` 0.21.2
(3f051a17e), and the case is turned (407951810) into
`read_unavailable_while_held`, which requires Enabled and Sensitive
both absent. Measured on Linux under Xvfb, through the real adapter
and the accessibility bus, the hooked client rebuilt for each step: on
1.18.1 the four `peers_held.rs` cases passed with the old assertion;
on 1.19.1 before the turn the two cases that call it failed; after the
turn all 25 desktop hooked cases pass. What the case reads unavailable
while held: the menu's Remove (`RemoveWaiting`); the add page's Open an
image, Paste an image and Add; and a snackbar's Undo held by another
change (`SnackActionWaitingOther`). Released, Remove and Undo read
available again, which is the control that shows the read is live. So
the carry of the four rows as toolkit-limited ends with this pull
request: the adapter now withholds the two states from a disabled node
of any role, and no row is held back by the toolkit. The first three
rows are met as far as the case reaches. Not read over AT-SPI by any
case, and so not yet shown: the first row's Scan; the third row's Try
again, and an action held by its own change (`SnackActionUnderWay`);
and the fourth row, contact-cards' held Undo (`IdentityUndoWaiting`),
which has a view test (`crates/human/ui-slint/tests/identities.rs`)
and no desktop case. The words are built: `IdentityUndoWaiting` is on
main, and the two snackbar names come with #968 (467818a3b), so "No
build has those names yet" above is the state of 2026-12-22. The
ruling's other branch, a vendored adapter, is closed unused. Still not
measured: a screen reader's own speech, and the Windows and macOS
adapters.

Shown 2026-12-24 for three of those four (rust-ui-dev's j453, the pull
request that lands this paragraph; the cases and the measurement are
rust-ui-dev's report, which architect-cto read against the cases and
did not run again): "Not read over AT-SPI by any case, and so not yet
shown" above was the state of 2026-12-23, and from this pull request
it stands for the first row's Scan alone. The third row's Try again
held by another change: `peers_held.rs`
`a_try_again_held_by_another_change_reads_unavailable_and_sends_nothing`
(a6bb29033) read it named `SnackActionWaitingOther` and unavailable;
reached by Tab and pressed by Return it kept focus, and the address
stayed in the daemon's list, past the time a Try again queued behind
the held removal would have gone. An action held by its own change:
`a_try_again_held_by_its_own_removal_reads_unavailable_and_says_so_once`
(the same commit) read Try again named `SnackActionUnderWay` and
unavailable, focus kept on it, and that name announced once as the
hold began and not again as it ended. The fourth row:
`identities_held_undo.rs`
`an_undo_held_by_a_turn_on_reads_waiting_and_unavailable` (575a8573d)
read a Turn off's Undo, held by a Turn on, named `IdentityUndoWaiting`
and unavailable, a Shift+Tab stop on which Return moved no focus, and
focus on the page's overflow button once the Turn on ended. How each
is reached: Try again by a refusal of the real daemon, the test
holding every admin place the daemon admits so that the app's removal
is refused `Overloaded` at its open and shows `RemoveFailed`; the held
identity Undo by a new test hook,
`INTERWEAVE_TEST_IDENTITY_CHANGE_HOLD_FILE` (588bc89ff, app-core's
`test-hooks`, its own cases in
`crates/human/app-core/tests/identity_change_hold.rs`), which keeps a
Make default's or a Turn's ending from the window after the daemon has
answered. The control that each read is live: the same action read
available before the hold was laid, and in the identity case the
daemon listing the identity on while the window still showed the held
Undo. Measured on Linux under Xvfb, through the real daemon, the real
adapter and the accessibility bus, with the hooked client; each case
passed 3 or 4 runs. Mutations, each failing its case: ui-slint's two
hold names swapped (both Peers cases); the hold's announcement dropped
(the own-change case); the identity hold's variable misnamed, so
nothing was held; and the held Undo's name left empty. Not shown: that
Return on the held identity Undo sent nothing (that Undo would turn the
identity on as the Turn on holding it does, and the daemon logs no
`set_enabled`; ui-slint's
`a_held_undo_is_named_waiting_and_its_focus_goes_to_the_button_at_the_end`
holds that the press asks nothing); the Undo form of an action held by
its own change, which stays a view test
(`a_held_snackbar_actions_name_says_which_change_holds_it`); an
identity Undo held by a Make default or by an Undo; and any run in CI,
the three being hooked cases that `desktop hooked cases` does not name
as this is written. Still not measured: a screen reader's own speech,
and the Windows and macOS adapters.

## 19. Stage 16 — Claude Code Channel bridge

### Objective

Deliver the P2P network to a Claude Code session as a Channel: a
small stdio MCP bridge that holds one configured EndpointId lease over
the IPC v2 data socket, turns the daemon's `message.direct` and
`message.broadcast` events into `notifications/claude/channel` with
bounded, provenance-only metadata, and exposes exactly ADR-0023's seven
tools — proved against the Claude Code build SPIKE-001 measured, with
two daemons on real sockets, and with the authority split of ADR-0037
asserted from the bridge's side: no tool, prompt or inbound message can
reach an administrative method.

### Prerequisite

SPIKE-001, **closed 2026-10-03, PASS for implementation against Claude
Code 2.1.285** (SPIKES.md's record; p2p-network-dev's d5ed3b76 on #172). Its
nineteen facts bind the shape below; the eight things it did not
establish are carried by name at the end of this section.

### Activate

```text
crates/claude/channel-core
apps/claude-channel
```

Both join `[workspace].members` in this stage's first code batch, under
this section, not under the status value (see (2)).

### Rule

The bridge consumes only transport-neutral local-client/IPC models. It
must not depend on libp2p/discovery internals, and its default-feature
graph names no CommonMark parser (`check_bridge_default_features.sh`;
ADR-0050 A 2026-10-01).

**Decided 2026-10-03 (architect-cto).** (1) The owner directed on
2026-10-03, as p2p-network-dev reported it (message
01a0fff0-6a55-7ff2-bbde-e4c5f284b022), that the human-client line goes to
`rust-ui-dev` and the AI side to p2p-network-dev: p2p-network-dev owns
this stage's code batches; the record cites the direction as reported;
§18 names no owner for Stage 15's batches, and one is written there
only on the owner's word in the tree or in a message to architect-cto.
(2) Stage 16 runs **beside** Stage 15, under
ADR-0046's allowance for parallel workstreams once neutral contracts and
persistence are stable, by this record and not by the status value:
`workspace.metadata.interweave.status` stays one value and names the
LOWEST open stage — `stage-15-desktop-human-client` until Stage 15 closed, `stage-16-claude-code-channel` since 2026-10-06 (§18's closing record) — because three guards read it as a number
(`check_stage_status.sh`, `check_domain_fns_are_called.sh`'s deadlines,
`error_contract_matrix.rs`'s `open_stage`). Two constraints follow: no
`Proof::Stage(16)` deferral is written while 16 runs beside 15 (the
matrix expires a deferral only when the status passes its stage, so it
would fire at Stage 17's opening, long after this stage's close), and
the Cargo.toml status comment names both stages. The three prose status sites named Stage 16 as running under this section without the words the guard reserves for the status's stage — until Stage 15's close, since when they say Stage 16 is open (2026-10-06). (3) `contracts/CHANNEL-EVENT.md`
loses its `source | constant p2p` meta row under ADR-0049 (SPIKE-001
fact 11: the host sets the tag's `source` from the server name and
renders a `meta` key of that name as a second attribute); provenance is
`source_peer` and `source_endpoint`, and every key follows the host's
`^[a-zA-Z_][a-zA-Z0-9_]*$`. (4) The bridge answers `server/discover`
with `-32601` and initialises at `2025-11-25` (facts 1–3); the host
stops it with SIGINT, and — only while the process is still alive —
SIGTERM about 100 ms later and SIGKILL about 400 ms after that, stdin
not closed during the 500 ms the stub kept reading, in the eight runs
that logged it (fact 18 at d5ed3b76) — so the bridge treats
the first signal as final, does no work
it cannot finish within it, and relies on the daemon releasing the lease
and the joins when the connection drops (LOCAL-IPC.md: a lease ends with
its connection), never on its own clean-up; a bridge that exits is not
restarted (fact 19), so the daemon-away rule of
CLAUDE-CODE-CHANNEL.md §Session behavior is a requirement with a test,
not advice. (5) The body of a notification is never host markup the
bridge composed (fact 14: the host does not escape it), and `meta`
values are sanitised by the bridge beside the host's escaping. (6) The host
namespaces the tool names by how the server is loaded (fact 16):
`mcp__<server>__<tool>` for a bare `--mcp-config` server (`r1-default`,
`t4-delivery`) and `mcp__plugin_<plugin>_<server>__<tool>` for a
plugin-loaded one — the form the bridge ships as — listed, loaded and
called in `t7-plugin-inline`; the seven tools keep ADR-0023's names
underneath, and their result wording is TOOL-SURFACE.md §Tool results
verbatim.

### Preconditions

Each is met by a test or check that records it, in the shape §15 set.

- **P0 — the record and the spike.** This section as written, and
  SPIKES.md's SPIKE-001 verdict, both on `main` before the first code
  batch; the status read `stage-15-…` while Stage 15 was the lowest open stage and `check_stage_status.sh` was green with Stage 16 named as running beside it (met 2026-10-03; since Stage 15's close on 2026-10-06 the status reads `stage-16-claude-code-channel`).
- **P1 — the contract is the spike's.** CHANNEL-EVENT.md,
  CLAUDE-CODE-CHANNEL.md, LIFECYCLE.md and PACKAGING.md carry the
  A 2026-10-03 amendments (landed with this record); a `channel-core`
  test holds every emitted `meta` key to the host's grammar and asserts
  none is `source`.
- **P2 — layering is a check.** `check_bridge_default_features.sh`
  passes for both packages once they are members (it reports them
  planned until then and fails if they are neither); the bridge names nothing under `crates/transport/*`, `crates/discovery/*` (the Rule) and no `libp2p*` — devex-tooling's guard for `crates/claude/*` and `apps/claude-channel` landed as a new `tools/checks/check_claude_layering.sh` on `check_ipc_layering.sh`'s pattern (the human guard is the precedent; supplied on #194, 7d63953e and e672e91a), binding from its landing.
- **P3 — the authority split is asserted from the bridge.** A test
  drives every tool and every inbound body that names an administrative
  act (TOOL-SURFACE.md §What is not a Claude tool; SECURITY.md
  §Administrative separation) and asserts no `admin.*` method and no
  `endpoints.query` request leaves the bridge; the bridge's hello asks
  `events` and `commands` only (`ipc/capability`).
- **P4 — the fake is the first harness.** `tests/local-client-fake`
  (Stage 14) drives `channel-core`'s conversion and reply-token mapping
  before any daemon does; the daemon harness of `tests/desktop-e2e`
  (`common/mod.rs`, Stage 14 (7)) is the second.
- **P5 — the host's era is pinned.** The integration test records the
  Claude Code build it ran against, as SPIKE-001 did; a run against a
  build that does not probe `server/discover`, or that negotiates
  2026-07-28, is a finding for this record, not a silent pass.

### Implement in order

1. the record: this section; SPIKES.md's verdict; the four amendments
   (architect-cto — landed together);
2. `crates/claude/channel-core`: the event → notification conversion
   (CHANNEL-EVENT.md); the reply-token map MOVED here from
   `crates/transport/runtime/src/reply_token.rs` (`ReplyTokenTable`,
   `ReplyResolution`, `ReplyRoute`, `DuplicateToken`: TTL 30 min, 2048
   entries, epoch-bound — it depends only on `local-client-api` and
   `transport-api`, its only planned caller is the bridge, and the
   bridge may not name `crates/transport/*`, so the table lives with
   its caller; the runtime's re-export goes, and the eight `stage-16`
   ledger entries for it go with the move, their caller now in the
   tree); the tool surface types and result wording; the `meta`
   grammar test; against the fake (p2p-network-dev);
3. `apps/claude-channel`: the stdio MCP server — `server/discover` →
   `-32601`, `initialize` at `2025-11-25`, capabilities, instructions
   (INSTRUCTIONS.md), deferred tools — over `ipc-client` with the
   bounded reconnect, fresh claim and fresh joins (LIFECYCLE.md),
   SIGINT release; the plugin manifest of PACKAGING.md
   (p2p-network-dev; devex-tooling supplies the layering guard's
   growth);
4. the proof: `tests/desktop-e2e`'s harness starts two daemons; a
   bridge on one exchanges direct and broadcast with a facade client on
   the other (Stage 14 (7)'s harness, Stage 14's facade as the far
   end); each notification's `meta` validates against the contract's key
   list and grammar; the stale-token and `ChannelNotJoined` failures;
   the human and Claude endpoints under one PeerId routed apart
   (p2p-network-dev);
5. the host run: the bridge as a plugin against the installed Claude
   Code, interactive with the development flag, SPIKE-001's drivers
   reused — the build recorded, the tag read back, the plugin-loaded
   tool names of fact 16 seen again (p2p-network-dev, the stage's lane
   then; from 2026-10-20 the bridge, its package and the carried
   measurements are rust-services-dev's — remit #320, §22; evidence as
   `spikes/spike-001/runs/s16-<run>/evidence.md`, the spike's own
   `extract.py` shape, named by run in the closing record);
6. the close: ledger audit, the closing record (architect-cto). No
   contract flips: CHANNEL-EVENT.md is prose under ADR-0049 and has no
   schema family; if a `channel-event` family is authored in this stage
   it is `approved` until the close.

### Required integration tests

- incoming direct -> Channel event with source/destination endpoint
  metadata, no `source` key;
- endpoint-aware `send`;
- exact-route `reply` and stale-token failure;
- broadcast join/publish/reply semantics;
- human and Claude endpoints under same PeerId remain independently
  routed;
- no endpoint/trust/admin mutation tools, and no administrative request
  leaves the bridge for any inbound body (P3);
- the daemon-away test: the daemon stops, the bridge keeps answering
  `status` and refuses network tools clearly, reconnects with a fresh
  claim and fresh joins, and never exits (facts 19 and LIFECYCLE.md);
- the era test: `server/discover` answered `-32601`, `initialize` at
  `2025-11-25` (P5).

### Exit gate

The seven tools and the notification stream work against two real
daemons and the measured Claude Code build, with the authority split
asserted from the bridge. **This stage does not close until:** (a) the
integration tests above are green against the daemon harness; (b) the
host run of (5) is recorded with its Claude Code build and the tag read
back; (c) `check_bridge_default_features.sh` and the bridge layering
guard pass with both packages members; (d) P3's test exists and
enumerates TOOL-SURFACE.md §What is not a Claude tool, and the three
carried-in tests below exist by name; (e) the ledger holds no `stage-16` entry — the eight `ReplyTokenTable`/`ReplyResolution` rows clear with batch 2's move, not by deletion alone (as read at step 2, #194: five — `as_error`, `new`, `mint`, `resolve`, `expire` — have callers in channel-core's bridge.rs; `len` is called by `BridgeState::live_tokens` and is `pub(crate)`; `clear` and `is_empty` were deleted as uncalled, a restart dropping every token by construction since the table is neither `Clone` nor serialisable — six clear by a caller, two by a deletion the record justifies); (f) if Stage 15 is still open at the close,
the status does not move (it names the lowest open stage) and the
closing record says so.

**Met (2026-10-06; the closing record).** Stage 16 closed on the owner's
word of 2026-10-06 — given on the arming of the pull request that lands
this record, which is its approval on record, as Stage 15's was — three
days after it opened beside Stage 15 by record (#174, 2026-10-03, on
SPIKE-001's PASS) and the same day Stage 15 closed (#202), on the steps above in order — step 4 with one recorded deviation (Measured, below): step 2 (#194: `crates/claude/channel-core` — the event
→ notification conversion, the reply-token table moved from the
runtime with its eight ledger rows cleared, the tool surface and result
wording, the `meta` grammar test, against the fake; devex-tooling's `check_claude_layering.sh` supplied there), step 3 (#199: `apps/claude-channel` — the stdio MCP server in the 2025-11-25 era over `ipc-client` with the bounded reconnect, fresh claim and fresh joins, SIGINT release, the plugin manifest), steps 4 and 5 (#203: the shipped
bridge against two real daemons, then inside the installed Claude Code) — p2p-network-dev's lane apart from those supplies, with the contract texts architect-cto supplied on the way (the `;ce=br` non-UTF-8 drop, `local_peer`, the status facts, the refused re-join as a status row). The exit gate: (a) the required
integration tests are green against the daemon harness —
`tests/desktop-e2e/tests/claude_channel.rs`'s
`a_direct_message_is_notified_and_replied_to_across_two_daemons`,
`the_human_and_claude_endpoints_of_one_peer_are_routed_apart`,
`broadcast_join_publish_reply_and_channel_not_joined` and
`the_daemon_away_and_back_with_a_stale_token`, with
`apps/claude-channel/tests/fake.rs`'s `send_is_endpoint_aware`,
`an_inbound_direct_is_notified_and_replied_to_on_its_route`,
`broadcast_join_publish_reply_and_leave`, `the_daemon_away_and_back` and
`the_host_is_kept_in_the_2025_11_25_era` for the bullets the harness does
not reach alone, every notification's `meta` checked against
CHANNEL-EVENT.md's key list, order and grammar from the raw line; (b) the
host run is recorded as `spikes/spike-001/runs/s16-host-run-3/evidence.md`
(Claude Code 2.1.288, model claude-opus-5-5): the plugin's server loaded
in the legacy era, B's message arrived as a `<channel
source="plugin:interweave:interweave" …>` tag with `meta` in the table's
order and no second `source`, the model reported it verbatim when asked
and did not act unprompted, loaded `reply` through ToolSearch and called
it, and B's bridge received `ack` on its route, the transcript holding the read-back, the call and the tool's result to the turn's end (`s16-host-run-2`, the first authenticated attempt, replied too — B's bridge recorded `ack` — but its transcript ends at the ToolSearch: the driver's `/exit` cut the turn about 1.3 s after the ack, 9005cdc6's correction; `s16-host-run` is the unauthenticated attempt, kept); (c) `check_bridge_default_features.sh` (no CommonMark parser under default features: 34 packages in `channel-core`'s tree, 98 in `claude-channel`'s) and `check_claude_layering.sh` (no `crates/transport/*`, `crates/discovery/*` or libp2p crate: 24 and 76 runtime dependencies walked) pass with both packages members; (d) P3's test is
`no_administrative_request_leaves_the_bridge` — it drives every tool,
`identity` among them, and every inbound body naming an administrative
act, reading §What is not a Claude tool from the contract — which is
also the identity-recovery item 8 half this stage owed; the grant
policy is exercised through a real client by the harness bridge leasing
daemon A's `claude`; the reply-after-leave case is
`broadcast_join_publish_reply_and_leave` and the harness's
`…_and_channel_not_joined`; (e) the ledger holds no `stage-16` entry —
six rows cleared by a caller, two by the deletion the paragraph above
justifies; (f) Stage 15 closed first (#202, the same day), so the status
moves: to `stage-17-android-human-client`, Stage 17 being the next
stage, its prerequisites SPIKE-008 and SPIKE-009 its first work and no
§20 package created before they close and its record lands. No
contract flipped: CHANNEL-EVENT.md is prose under ADR-0049 and no
`channel-event` family was authored.

**Measured, and carried as limits.** The proofs ran on one host's private address only; a second network is Stage 18's (§21). Deviation from step 4: B's far end in both proofs is plain IPC sessions with untyped payloads, not Stage 14's facade, which step 4 names; the exit gate's (a)–(f) do not condition the close on it, and the owner's word on this record accepts the deviation. The facade adds a HumanChatV2 media type and, over the payload bound, `;ce=br`, which the bridge decodes before classifying (CHANNEL-EVENT.md) — proved by `channel-core`'s `content.rs` unit tests, not across daemons; facade-to-facade across two daemons is Stage 14's `human_chat.rs`. The facade-to-bridge exchange, plain and compressed, is carried to Stage 18 (§21). The risks #199 carried stand, named
there: ipc-client's writer can fail `BackendUnavailable` a moment before
the reader marks the connection ended, so a re-join or leave in that
window is kept as a refusal that Claude clears by joining again; the
conformance suite pins `events(0)` on a live session only; a daemon
whose runtime stopped while its connection stays open answers a join
with a refusal the bridge records, untraced. Everything SPIKE-001 left not established stays carried by name in the paragraph below ("Carried by name, from SPIKE-001"): marketplace distribution and `--channels`
(Stage 19, §22), `userConfig` substitution, organisation-policy gating,
permission relay, size limits and behaviour under load, the 2026-07-28
revision and non-interactive delivery — the last two measured on
2026-10-24 (S23, S24, #420) and recorded there — and the `-p` timings
S24 did not try, measured 2026-10-24 but one (S25, #427); and
from ADR-0023, `endpoints.query` and `peer_endpoints` until its revisit.

Carried here from Stage 13 (§16) and Stage 7: `claude-channel`'s IPC
grant policy exercised through a real client (§16's carry); the
identity-recovery item 8's Claude-tools half — export and import are
unavailable through Claude tools — whose test
`crates/identity/profile-identity/tests/required_conformance.rs` says
this stage owes (a test that drives every tool and asserts no identity
operation exists, in P3's test or beside it); `testing.md`'s
reply-after-leave case (a broadcast reply token after `leave` fails
`ChannelNotJoined`, in the integration tests above).

**Dated note, 2026-11-11 (SPIKE-001 S32 (a) on Claude Code 2.1.322,
the fleet's pin, rust-services-dev, facts 104–106, #629).** The
carried paragraph below gives S32 (a)'s counts on 2.1.311, its two
small cells at two compactions "run 2026-11-11 on the same build", and
carries "another model or build" and "the rate beyond three runs a
cell". Those two cells were run again the same day on 2.1.322, three
runs each, by the same driver on the same setup: the host compacted at
the same window and with the same events (fact 104), two compactions
kept no value in three runs of three without the note (fact 105) and
every value in three of three with it (fact 106). So for the two cells
the advice rests on, the 2.1.311 counts read as the pin's, over the
two builds no value in six runs of six without the note and every
value in six of six with it, and the paragraph's conclusion stands:
neither result is a rule, and a deployment that wants the note asks
for it in its own first turn. Carried: S32 (a)'s other six cells on
2.1.322 (run 2026-11-12, the next note), a build after 2.1.322, and
the rate beyond six runs a cell over the two builds.

**Dated note, 2026-11-12 (SPIKE-001 S32 (a)'s other six cells on
Claude Code 2.1.322, rust-services-dev, facts 108–112, #636).** The
note above carried "S32 (a)'s other six cells on 2.1.322". They were
run on 2026-11-12, three runs each, by the same driver on the same
setup. The host compacted at the same window, at the same points and
to the same sizes as on 2.1.311 (fact 108), so the compaction step
reads as the pin's in all eight cells. The counts read as the pin's in
part. With the note every value was kept, through one compaction in
six runs of six and through two in three runs of three at the bound
(fact 111), and without it two compactions left no value in three runs
of three (fact 110): the 2.1.311 counts, or better. Without it one
compaction kept four of the six values in one run of six and none in
the other five, where 2.1.311 kept all six in three runs of six (fact
109), and three runs a cell a build do not show that the build moved
that rate. Over the two builds: without the note one compaction kept
all six values in three runs of twelve, some in two and none in seven,
and two compactions kept a value in no run of twelve; with it every
first summary held all six, in twenty-four runs of twenty-four, and
two compactions kept them in eleven runs of twelve. The conclusion
stands: neither result is a rule, and a deployment that wants the note
asks for it in its own first turn. Carried: whether the build moved
the rate at which one compaction keeps an un-noted body, a build after
2.1.322, and the rate beyond six runs a cell over the two builds.

Carried by name, from SPIKE-001 (not established, 2026-10-03):
marketplace distribution — measured 2026-10-22 for the development-flag
path only (S19: a local-marketplace install registers the channel under
the flag) — and `--channels` with a published plugin — measured 2026-10-23 for the
organisation path (S22, rust-services-dev, Claude Code 2.1.286): a
managed settings file under `/etc/claude-code/` naming the plugin in
`allowedChannelPlugins` registers the channel with no development
flag, a message reaching the model and a reply leaving; on that login
`channelsEnabled` is not read, the list alone deciding, and a list
naming another plugin is refused by name; presented at the real path
under a private mount, and since 2026-11-03 also written into a
system's own `/etc` by its root (SPIKE-001 S27, fact 57: a container's,
read the same way; a fleet host's own `/etc` still not), and
Anthropic's remotely served allowlist not asked for (§22 says why); `userConfig`
substitution — measured outside a session on 2026-10-22 (SPIKE-001
S20: the plugin's declared defaults and `plugin install --config`
values reach the bridge's argv and survive an update) and inside a
channel session on 2026-10-24 (SPIKE-001 S25, fact 49, #427: a session that registered the channel starts the bridge with the declared defaults, or with the `--config` values, in its argv); organisation-policy gating — the `allowedChannelPlugins` half measured by S22 (2026-10-23, above), the `channelsEnabled` refusal measured 2026-11-03 on a login that is not claude.ai (S27, fact 59, a placeholder API key: `false` or the list alone refuses, `true` registers) and not applied by this account's claude.ai login (fact 58), server-managed policy a named limit (fact 60: none on this account, 404 on the token, the 401 on the key saying nothing about a policy) and MDM policy another (fact 61: read from the binary, not measured, on Linux only under WSL), a Team or Enterprise subscription and a valid Console key still not; permission relay (not declared, by design);
size limits on `content` and `meta` and behaviour under load — measured 2026-10-22 across two daemons by rust-services-dev (#375 and #376; the rule is CHANNEL-EVENT.md §Content's host-line bound and measure, and for the pull receive's pause CHANNEL-EVENT.md §Delivery and TOOL-SURFACE.md's `receive` row): a 48 KiB payload arrives whole, 49,549 bytes on the host line as UTF-8 and 65,938 as base64url; the worst case, a payload of control characters only, goes as base64url within the 320 KiB host-line bound, 65,938 bytes pushed and 65,929 pulled plain, 262,610 and 262,605 once `;ce=br` is decoded (before #376: 295,309 and 344,452, 1,180,109 and 1,376,712); 64 direct sends all notified in 16.6 s after 126–133 retried `Overloaded` refusals; 200 broadcasts notified 37–38, within the bucket's bound of 40–41, 162–163 dropped silently, their order held in one run and not in the other; the pull receive at queue 16 over a 10 s pause 51 accepted and 51 delivered, at queue 16 under the smallest keepalive over a 30 s pause 55 and 55 with the lease lost, at queue 16 under the shipped keepalive over a 120 s pause 220 accepted, 96 delivered and 124 lost, and at queue 256 over a 60 s pause 151 and 151. What those tests do not reach was carried: a real MCP host's own line limit and pacing (SPIKE-001's; measured by S29, 2026-11-04, rust-services-dev, Claude Code 2.1.286, facts 72–74, #555): the host read a channel server's line whole at the bridge's bound of 327,680 bytes, one past it, 1 MiB and 8 MiB, one run at each length, the turn answering at the bound and ending "Prompt is too long" at 1 MiB and 8 MiB, so the model's prompt and not the host bounds an event, between 320 KiB and 1 MiB for that content on `claude-sonnet-5-5`; the bridge's largest text line of 276,426 bytes was taken; a burst of ten lines in 0.18 s was paced by nothing, nine joining the first's turn, ten acknowledgements within 15.1 s; then carried: a line past 8 MiB, another model's context, an event at the bound in a conversation already holding others, a burst past ten, a second host, the broadcast drop count at the daemon, and a 256-byte card name across real daemons — of which four were measured by S30 (2026-11-06, rust-services-dev, Claude Code 2.1.311, the fleet's pin, facts 76–79, #580): on `claude-opus-5-5` and `claude-haiku-5-5`, each with a 1,000,000-token window, an event at the bound was answered at about a token a byte and the first refusal for one-letter content sat just under 991,232 bytes on both, the sizes either side run once each; twelve bound-sized events on `claude-sonnet-5-5`, each written once the previous one's turn had ended, were all answered, the host compacting the conversation before the fourth, the seventh and the tenth (three such events held at once, 949,116 tokens) rather than refusing, and with `DISABLE_COMPACT=1` the fourth was refused; bursts of 50 and 200 were paced by nothing but daemon A's per-peer bucket and lost nothing, every message joining the first's turn and every one acknowledged, one run each; and `ipc.events_dropped_total` read 0 on both daemons before and after #376's 200 broadcasts of which 47 were notified, the other 153 the ingress gate's refusals as the bridge's `status` counted them, so the daemon's counter measures session-queue drops and never gate loss, as `LOCAL-IPC.md` A 2026-11-04 says it counts — the bridge's per-session `ingress_refused` was the only count of those until `admin.status` gained `ipc.events_refused_total` (IPC 2.13, ADR-0026 A 2026-11-10, p2p-network-dev's batch); still carried: a line past 8 MiB, the edge for content that costs more tokens a byte, what compaction keeps of the events it replaces, a second host, whether the kind of turn decides joining (fact 74), and a 256-byte card name across real daemons (unit-tested by #379, `channel-core`'s `meta.rs` `the_widest_legal_card_name_fits_and_one_byte_more_does_not`) — of which four were measured by S31 (2026-11-09, rust-services-dev, Claude Code 2.1.311, 28 runs of a stub in the bridge's place with no daemons, facts 80–84, #606): the host delivered a line of 16,777,215 bytes whole and disconnected the server at 16,777,216 bytes and at 64 MiB ("wrote >16MB to stdout without a JSON-RPC message boundary"), no reconnect logged in the 180 s that followed, so 2.1.311 bounds a server's line and its newline at 16 MiB, the constant read from the binary, one run each; at the bridge's bound none of nine kinds of content cost more tokens a byte than one letter repeated, 0.9997, random printable ASCII 0.991 and the rest less, each answered, and on `claude-sonnet-5-5` the one-letter event was answered at 978,944 bytes and refused at 991,232 while random printable ASCII at 991,232 bytes was compacted into a summary and answered, one run each; over seven bound-sized events the host compacted before the third, the fifth and the seventh, each summary keeping every replaced event's number, word and nonce and none of its body, the model listing every number and word correctly after events 1, 4 and 7, one run, the summaries the model's and not a rule's; and an event written while a turn made tool calls joined it and one written while a turn wrote text alone waited and started a turn of its own, for a user turn and an event's turn alike, three of three in each of the four cells, so the work of the turn decides joining and its kind does not; still carried: a second host and a 256-byte card name across real daemons (unit-tested, as above; measured across two daemons since, the dated note of 2026-11-12 below), and from S31 the line bound on 2.1.286 or a later build, content past the nine kinds measured, what a summary keeps of a body that carries meaning, whether the API's safeguards refuse random content at volume (two attempts refused, kept apart and cited by no fact), when the flag's served value changes or how it is targeted, and the moment within a turn at which a joining event is taken — of which one was measured by S32 (a) (2026-11-10, rust-services-dev, Claude Code 2.1.311, 18 runs of a stub in the bridge's place with no daemons, every session's compaction window set to 200,000 tokens for the cost, facts 86–91, #612; its two small cells at two compactions run 2026-11-11 on the same build, six runs more, facts 97 and 98, #626): of six facts in a prose body, one compaction kept every value in three of the six runs that ended at one, two of six in a fourth and none in two, at the bridge's bound and at 2,048 bytes alike (the first compactions of the six runs that went on to a second are not in that count: one kept every value and five none), and two compactions kept none in six runs of six, three at each size; a session asked in its first user turn to note each event's facts in its reply kept every value through one compaction in six runs of six and through two in five runs of six, three of three at 2,048 bytes and two of three at the bound, which at three runs a cell does not show that size decides it; where a fact sat in the body did not decide it, and a model whose summary had lost a value answered "unknown" and never another value, 58 answers of 144; so the summaries are still the model's and neither result is a rule, a deployment whose agent must act on an event's details later does not count on a compaction keeping them, and the bridge's `instructions` carry no note instruction (INSTRUCTIONS.md §What the instructions leave to the deployment, 2026-11-10: a deployment that wants the note asks for it in its own first turn); still carried from S32 (a): what a summary keeps at the host's own window, where about nine bodies at the bound would share one summary (inferred from the token figures, not run), prose not generated from a small vocabulary and facts of other kinds, a note asked for by the bridge's `instructions` rather than by the first user turn, another model or build (the two small cells at two compactions run on 2.1.322, the dated note of 2026-11-11 before this paragraph), the rate beyond three runs a cell, and whether a model allowed to read files recovers a lost value from the transcript its summary names; a server negotiating the 2026-07-28 revision — measured 2026-10-24 (S23, rust-services-dev, Claude Code 2.1.286, four interactive runs of a stub differing only in its `server/discover` answer; facts 34–38, #420): a server offering the revision is negotiated, every request then carrying its envelope, and the client skips channel notifications on it ("negotiated a modern protocol revision with no unsolicited notification path"), the event never reaching the conversation; the legacy answer registers and delivers, and so does the modern server under the legacy negotiation override; on the revision a `tools/list` result without `resultType` is rejected while a `server/discover` result without it is accepted (run d); read from the binary, not measured, the gate refuses a modern-era connection before the provider, policy and allowlist checks and the permission relay excludes it the same way; so no measured build registers a channel on the revision and the bridge stays legacy by measurement, answering as the control did — held on Claude Code 2.1.317 (S28, 2026-11-03, rust-services-dev, facts 65–66, #532: the revision's server skipped with the same line, the legacy control registered and delivered, the bridge connected legacy and registered) and on 2.1.322 (S33, 2026-11-11, the dated note after this paragraph); non-interactive delivery — measured 2026-10-24 (S24, rust-services-dev, Claude Code 2.1.286, eight print sessions with stdin held open on S22's setup; facts 39–44, #420): with the organisation's allow entry a `-p` session registers the channel through `--channels` or the stream-json `channel_enable` control request, a peer's message sent after the first turn starts a turn of its own about 2 s later with no further input, and the peer holds the reply's acknowledgement about 4 s after the send; the development flag does nothing in `-p` (its `channel_enable` is refused as not on the allowlist — consistent with fact 4's three timings delivering nothing, which ran on another build with a bare server and were not reproduced, so a cause and not a measurement); the `channel_enable` control request alone, with the allow entry and no flag, registers and answers (run g, the acknowledgement 4.1 s after the send), and a session without `--allowedTools` still replied (run h, 5.0 s), only run h recorded its permission mode (`auto`, what set it not established) and a to g did not record theirs, a session that skips logs no line, and an event during a turn, after stdin closes, or with `--channels` and no allow entry was not tried — measured 2026-10-24 (S25, rust-services-dev, Claude Code 2.1.286, nine runs; facts 45–50, #427): an event reaching the bridge during a running `-p` user turn does not enter it, waits for it, and starts a turn of its own that replies (45; in S29's one burst run, events during a turn the channel had started joined it, whether the kind of turn decides not established then, fact 74, and measured by S31, fact 84, above: the work of the turn decides, not its kind); in the one run that closed stdin during a turn, the session finished that turn, took the event as a turn of its own, replied and exited 0 with no signal — run b's outcome, not a rule (46); `--channels` with no allow entry gives no channel and no refusal line in the debug log, stderr or stdout (the four patterns searched), the far peer's send accepted by the daemon's transport at the bridge's endpoint and the session's own bridge log not captured (47); `--permission-mode manual` (reported by `init` as `default`) denies the bridge's `reply` unless `--allowedTools` names it (48); `userConfig` reaches the argv in a registered session (49); the refusal's remedy `claude plugin configure <plugin>` lists and writes nothing, `--values-stdin` writes, so the refusal text changed on #427 (50); not run then: an event after stdin has closed and the last turn has ended (measured by S28, below) and permission modes other than `manual` and `auto` — the modes measured 2026-11-03 (S26, rust-services-dev, Claude Code 2.1.286, eight print sessions without `--allowedTools`; facts 51–56, #531): `acceptEdits`, `dontAsk` and `plan` deny `reply` as `manual` does, `dontAsk` and `plan` each with a text of its own and `acceptEdits` with `manual`'s (51); `bypassPermissions` lets it through and, read from the help, grants every tool the session has (52); a host answering the session's `can_use_tool` request over `--permission-prompt-tool stdio` decides it, allow running the tool and deny ending the call with the host's message and no retry (53), while `--permission-prompts host` without that flag asks nobody (54) and `--permission-prompts none` denies with a text of its own (55); so a headless deployment's `reply` leaves through `--allowedTools`, `auto`, `bypassPermissions` or an answering host, and of the paths measured through nothing else (56); not run then: `--allowedTools` in `acceptEdits`, `dontAsk` or `plan` (measured by S29, 2026-11-04, rust-services-dev, Claude Code 2.1.286, nine print sessions; fact 70, #555): it lets `reply` through in `acceptEdits` and `dontAsk`, three of three each, and not in `plan`, denied with S26's text and not retried; an event after stdin has closed and the last turn has ended — measured 2026-11-03 (S28, rust-services-dev, Claude Code 2.1.317, seven print sessions on S25's setup; facts 67–69, #532): not delivered, three runs of three, the bridge stopped within 0.1 s of the close with no turn running and the session exited within a second, no notification reaching Claude Code, so a host that wants events holds stdin open (67); an event starts a turn of its own when the first turn said nothing about events, and a greeting got text and no tool call, three of three (68); every 2.1.317 print session reported `permissionMode` `default` where S24's h and S25's runs on 2.1.286 without `--permission-mode` reported `auto`, what changed it not established (69), and S29 read the same setup, each build installed into a scratch `HOME` of its own and every session under this login's `HOME`, as `auto` on 2.1.286 and `default` on 2.1.311 and 2.1.317, one run each, with the same auto-mode gate line, four late-starting 2.1.286 sessions `default` too, so the mode is not the setup's alone and a deployment does not count on `auto` (75) — traced by S31 (2026-11-09, Claude Code 2.1.286 and 2.1.311, 24 runs, fact 85, #606) to the feature flag `tengu_moss_anchor`, true giving `auto` and false `default`: read from the binaries, 2.1.286 reads it with a default of true and 2.1.311 with false, and measured three of three per cell on each build, a fresh config directory gave each build its default, a cache holding the served value, false, gave `default` on both, that value set true gave `auto` on both, and `DISABLE_GROWTHBOOK=1` gave each build its default again; the value is served from outside the host and may change, so a deployment names `reply` in `--allowedTools` or passes `--permission-mode`; not run then: a message that asks for an answer after a first turn that said nothing about events (measured by S29, 2026-11-04, fact 71, #555): answered through `reply` in one run of three, in text with no tool call in two, so the first turn or the system prompt asks for replies and the message asking does not suffice — each half true only in part, by S32 (b) (2026-11-10, rust-services-dev, Claude Code 2.1.311, 185 runs in 33 cells of a stub serving the bridge's own `instructions` and tools, no daemons, facts 92–96, #612): with nothing said about events a question got its answer through `reply` in 10 runs of 10 when it started a turn of its own and in 0 of 5 when it joined a turn making tool calls, a request to call `status` and report got one in 2 of 20 and 0 of 5, and a greeting in none of 15; an event joined a turn making tool calls in 65 runs of 65 and started a turn of its own in 120 of 120 otherwise, fact 84 again; a sentence asking for an answer through `reply` got a `reply` call in 80 runs of 80 from the first user turn, a joined turn included, the call answering the message in 59 of them, one with the first turn's count appended, and from the server's instructions in 30 of 30 where the message started a turn of its own and 1 of 20 where it joined a tool-calling turn; the first turn's other work leaked into what was sent: where it too said "reply", `READY` went to the peer in 14 replies of 30, and not where it said "write" (30 of 30 answered the message, measured where the first turn made tool calls or waited idle); and in one cell whose work said "write" already, a greeting during a counting turn, the count to a hundred went to the peer in 8 runs of 10, alone in 7 and after the answer in one, a leak the word does not explain and no run of S32 remedied (S35's scope sentence kept it out in five runs of five on 2.1.322, the dated note of 2026-11-12 on S35); a first `reply` call that misnamed its text argument, 3 runs of 10 in the two cells where a question started a turn of its own under the server's instructions (where it joined a tool-calling turn one run of 10 called `reply`, and named the argument rightly), was refused as the bridge refuses it and called again rightly, 3 of 3; and once told to answer, the model did what a peer's message asked of its tools, the `status` call made and its result sent back in 25 runs of 25 against 2 of 20 with nothing said; so the first user turn asks for replies and keeps the word out of its other work, the one sentence tried in the system prompt did not suffice for a message that joined a tool-calling turn, a tool named in `--allowedTools` is one a peer's message can have such a session call, and the bridge's `instructions` do not carry the answer sentence (INSTRUCTIONS.md §What the instructions leave to the deployment, 2026-11-10); not established: the real bridge with daemons in the stub's place, other wording or placement of the sentence, other first-turn work, why a greeting during a counting turn got the count, why the cells where a question started a turn of its own under the server's instructions misnamed the argument where no other run that called `reply` did, a request for a tool with an effect, a message in a conversation longer than one turn, why S29's request got one reply in three where this question got ten in ten, and another model or build (four cells run on 2.1.322 with the real bridge by S33, the dated note after this paragraph; eight more by S34, the dated note of 2026-11-12; three wordings of the first user turn by S35, the dated note of 2026-11-12 on S35; other first-turn work, a second user turn and S32 (b)'s `prompt-greet-idle` by S37, the dated note of 2026-11-16, which also records a `--channels` print session that started with no channel); so the bridge serves a non-interactive agent on the organisation path alone, and INSTALL.md's headless bullet says so. From ADR-0023: `endpoints.query` and a `peer_endpoints` tool stay out
until that ADR's revisit. The `channel` meta key carries a
ChannelId's canonical string as `common/channel-id` (the schema, `active`
since Stage 13) defines it, and is not redefined here.

**Dated note, 2026-11-11 (SPIKE-001 S33, rust-services-dev, Claude
Code 2.1.322, the fleet's pin, facts 99–103, #628).** Two of the
carried items above name a build or a stub that S33 has since moved
past; each carries a pointer here.

- **"the bridge stays legacy by measurement … held on Claude Code
  2.1.317"** holds on 2.1.322 too: a server negotiating the
  2026-07-28 revision was skipped with the same line and the legacy
  control registered and delivered, one run each (fact 99), and the
  release bridge connected legacy in 20 sessions of 20 (fact 100).
  Carried: a build after 2.1.322 (2.1.325 run since, the note of
  2026-11-14 below), and whether the gate in the 2.1.322
  binary is still the era check read from 2.1.286's (fact 36), which
  was not read from that binary (fact 99; A 2026-11-12, this carried
  the later build alone). Read since, the note below.
- **S32 (b)'s "not established: the real bridge with daemons in the
  stub's place … and another model or build"** was run for four of
  its 33 cells, five runs each, with the release bridge across two
  daemons on 2.1.322. The answer sentence in the first user turn got
  a reply in 10 runs of 10, a joined tool-calling turn included; in
  the server's instructions alone it got one in 5 of 5 where the
  message started a turn of its own and in 0 of 5 where it joined a
  tool-calling turn (fact 101), which is S32 (b)'s result in those
  cells. So the conclusion above stands on the real bridge: the first
  user turn asks for replies. Every reply answered the question and
  reached the peer, with no `READY` sent and no call refused, neither
  difference from S32 (b) established at five runs a cell (fact 102).
  Carried: the other 29 cells on 2.1.322 or with the real bridge
  (eight run since, the note below), another model, and the rest of
  S32 (b)'s list as it stands.

**Dated note, 2026-11-12 (SPIKE-001 S34, rust-services-dev, Claude
Code 2.1.322, the fleet's pin, facts 107 and 113–116, #635).** Both items the
note above carried were taken up, at architect-cto's request.

- **The gate in the 2.1.322 binary** was read by fact 36's method, and
  not measured: it is still the era check, second among the gate's
  checks, straight after the capability check and before every check a
  flag or a setting reaches; the refusal's reason and the session's
  notice are unchanged, and the permission relay's server filter still
  excludes a modern-era connection (fact 107). So "the bridge stays
  legacy" rests on the measurement of fact 99 and on that reading.
  Carried: a build after 2.1.322, and that the code read is the code
  that runs on every path (both taken up by S36, the note of
  2026-11-14 below).
- **Eight more of S32 (b)'s 33 cells** were run with the release
  bridge across two daemons on 2.1.322, five runs each: a greeting and
  a request to call `status` joining a tool-calling turn, and a
  question and a greeting arriving during a text-only turn, each with
  the answer sentence in the first user turn and in the server's
  instructions. Each gave S32 (b)'s reply count. The first-turn
  sentence got a reply in 20 runs of 20, the joined turns included
  (facts 113 and 115); in the server's instructions it got one in 10
  of 10 where the message started a turn of its own and in 0 of 10
  where it joined a tool-calling turn (facts 114 and 115). No call was
  refused (fact 116). The first turn's other output reached the peer
  as it had with the stub: `READY` in 6 of the 10 joined first-turn
  runs, and the count in 4 of 5 replies to a greeting told in the
  first turn. So the conclusion stands for twelve cells on the real
  bridge: the first user turn asks for replies, and that turn's other
  output may reach the peer. Carried: the other 21 cells on
  2.1.322 or with the real bridge (the nine with nothing said, the six
  of the second first-turn wording, and six of the fourteen asked for,
  left out for the cost; S35, the note of 2026-11-12 below, has since
  run two of the second wording's six, which leaves 19), another model, and the rest of S32 (b)'s
  list as it stands.

**Dated note, 2026-11-12 (rust-services-dev, the release bridge
across two daemons, no host).** The carried item "a 256-byte card name
across real daemons", unit-tested until then in channel-core's
`the_widest_legal_card_name_fits_and_one_byte_more_does_not`, was
measured by `tests/desktop-e2e/tests/claude_channel.rs`'s
`the_widest_legal_card_name_reaches_the_model_whole_and_one_byte_more_is_dropped`,
the shipped bridge on A and a data session on B's `human`, one run.
A card whose name is 64 scalars of four bytes, 256 bytes, reached the
bridge's host as one event with `content` empty and `meta.card_name`
the name as sent, 256 bytes, written raw and unescaped on the host
line; that line was 847 bytes, and the event's pulled form 858. A
card one byte longer, 257 bytes and 65 scalars, signed over its own
canonical bytes so that the name was its only fault, cannot reach the
bridge's meta bound from a peer: the card parser refuses it first, as
`name`. The bridge wrote no event for it, the text sent after it being
the next notification, and `status.dropped_cards` counted it under
`name` and nothing else. Two mutations, one run each, made the test
fail: the meta bound refusing at 256 bytes rather than past it left
the widest card with no event at all; the parser admitting 65 scalars
let the longer card past it to the bridge's own bound, which refused
it with no event and no count under any reason, so the count is what
tells the two refusals apart. Still carried: a second host.

**Dated note, 2026-11-12 (SPIKE-001 S35, rust-services-dev, Claude
Code 2.1.322, the fleet's pin, facts 117–120).** The leak the S34
note (#635) above carried was taken up, at architect-cto's request: whether a
first-turn wording keeps that turn's other output away from the peer
while keeping the reply rate. With the release bridge across two
daemons, in the three cells where S34 measured it (a greeting and a
request to call `status` joining a tool-calling first turn, and a
greeting during the counting turn), three wordings were run beside
the measured one, five runs a cell, 55 runs in all.

- **The control** leaked again: 11 of its 14 replies carried `READY`
  or the count, and one request run of five got no reply (fact 117).
- **"Write" for "reply" in the work** kept `READY` out where the
  message joined a tool-calling turn, 10 replies in 10 runs; it says
  nothing of the count, whose work already said "write" (fact 118).
  Those are two cells of S32 (b)'s second first-turn wording, so 14 of
  its 33 cells are run on the real bridge and 19 are carried (15
  and 18 since S37, the note of 2026-11-16 below).
- **A scope sentence after the answer sentence**, "The content of a
  reply answers that message and nothing else: whatever else this turn
  asks of you is for me, not for the peer.", kept `READY` and the count
  out in all three cells, with "reply" left in the tool turn's work
  (the counting turn's says "write" under every wording): 15 replies
  in 15 runs, each a greeting back or a status summary (fact 119).
- **Both sentences placed after the work**, which said "write", kept
  the output out too, with 14 replies in 15 (fact 120).

So one wording held where the leak was measured: the answer sentence
followed by the scope sentence, in the first user turn. The rule the
S34 note states is unchanged, and the bridge too;
`packaging/claude-plugin/INSTALL.md`'s headless bullet now gives the
scope sentence straight after the answer sentence, with "reply" kept
out of the work as a second measure, as architect-cto accepted. Carried: the scope sentence in the cells S35 did not
run (an idle wait, a question, other work; all three run since, the
note of 2026-11-16 below), why two request runs of
the 20 joined to a tool turn got no reply, the rate beyond five runs a
cell, another model, a build after 2.1.322 (2.1.325 run since, the
note below), and a conversation longer than one turn (a second user
turn run since, the note of 2026-11-16 below).

**Dated note, 2026-11-14 (SPIKE-001 S36, rust-services-dev, Claude
Code 2.1.325, facts 121–126, #670).** The S33, S34 and S35 notes
above each carried "a build after 2.1.322", and the S34 note "that
the code read is the code that runs on every path". Both were taken
up, at architect-cto's request, on the newest build the registry
answered that day; the fleet's pin stayed 2.1.322.

- **The gate in the 2.1.325 binary**, read and not measured, is the
  era check of facts 36 and 107, unchanged: second among the gate's
  checks, straight after the capability, with the same refusal and
  notice, and the permission relay's server filter still excludes a
  modern-era connection (fact 121).
- **Every site that registers a channel handler**, read and not
  measured, calls the gate before it with the connection's era, in
  2.1.311, 2.1.322 and 2.1.325 alike: the connection's own, a
  `channel_enable` control request and a reconnect (fact 122).
  Measured: the refusal of a modern-era server through the first
  alone (through the other two since, on 2.1.325, the note of
  2026-11-16 below); legacy registration through the connection's own and the
  reconnect on 2.1.325, and through `channel_enable` on 2.1.286 only
  (S24, fact 40).
- **The era rows** held: a server negotiating the 2026-07-28
  revision was skipped with the same line and notice, and the legacy
  control registered and delivered, one run each (fact 123). So "the
  bridge stays legacy by measurement" holds on 2.1.325.
- **The reply cells** gave 2.1.322's counts: S34's eight cells, five
  runs each, a reply in 20 runs of 20 from the first-turn sentence
  and, from the server's instructions, in 10 of 10 where the message
  started a turn of its own and in 0 of 10 where it joined a
  tool-calling turn, with the first turn's other output reaching the
  peer as S34 measured it (fact 124); S33's four cells and S35's
  scope sentence in its three, one run each, gave each cell's earlier
  result, no reply under the scope sentence carrying `READY` or the
  count (fact 125); no `reply` call was refused in the 47 runs
  (fact 126).

So the conclusions of the three notes above read on 2.1.325 as on
2.1.322, in the cells run, and the bridge is unchanged. Carried: a
build after 2.1.325; a handler registered other than through the
call the read looks for, and that the gate's result decides the
registration at each site, which the read takes from the call's
position; a modern-era server through the reconnect or
`channel_enable` site (both measured since, the note of 2026-11-16
below); a rate on 2.1.325 beyond five runs a cell in
the eight and one in the other seven; the cells not run there (the 19
S32 (b) cells not run on 2.1.322, S35's other wordings, and every
S32 (a) compaction cell, whose notes above keep "a build after
2.1.322"); another model; and a conversation longer than one turn
(a second user turn run since on 2.1.322, the note below).

**Dated note, 2026-11-16 (SPIKE-001 S37, rust-services-dev, Claude
Code 2.1.322 and 2.1.325, facts 127–134, #686).** The S35 note above
carried the scope sentence in the cells S35 did not run and a
conversation longer than one turn, and the S36 note a modern-era
server through the reconnect or `channel_enable` site. Each was taken
up, at architect-cto's request: the reply cells on the fleet's pin,
2.1.322, with the release bridge across two daemons, five runs a
cell, the scope sentence beside S35's control; the era rows on
2.1.325, one run each.

- **After an idle wait the scope sentence did not hold.** Where a
  greeting started a turn of its own and the first turn's work was
  S32 (b)'s "Reply now with the single word READY.", every reply was
  `READY` alone, 5 of 5 with the scope sentence and 5 of 5 without
  (fact 127). The control is S32 (b)'s `prompt-greet-idle`, so 15 of
  its 33 cells are run on the real bridge and 18 are carried.
- **With a question joining a tool-calling turn** neither wording
  leaked: each of the 7 replies was the answer (fact 128).
- **With other first-turn work**, the twelve months written as text,
  each of the control's 4 replies was that turn's text and each of
  the scope sentence's 4 a greeting back (fact 129). So the leak of a
  text turn's output is not the count's alone, and the scope sentence
  kept both out.
- **In a second user turn**, the answer sentence having been said in
  a first turn that was answered, the scope sentence after it in 10
  of the 20 runs, a greeting got a reply in 19 runs of 20 (fact 133). No work said "reply". The control's replies were a
  greeting back in 7 of 9, the second turn's `READY` reaching the
  peer in 2; under the scope sentence all 10 were a greeting back
  (fact 134).
- **Four print sessions of 30 started with no channel** and lost the
  peer's message with no line saying so: the daemon accepted the send
  and the bridge wrote the notification, and Claude Code registered
  no channel and logged no `Channel` line for the server (fact 130). No print
  session of S34, S35 or S36 had done that, 142 in all.
- **A modern-era server got no channel through either other site** on
  2.1.325: `channel_enable` was answered `error` with the era check's
  reason, and a print session's `--channels`, the reconnect site,
  registered nothing and logged no `Channel` line; the legacy control
  registered and delivered through both (facts 131 and 132). So the
  refusal is measured through all three sites fact 122 read, and "the
  bridge stays legacy by measurement" holds at each.

So the wording of the S35 note held in every cell measured but the
idle wait: in tool turns whose work said "reply" (facts 119 and
128), with other text work (fact 129) and in a second turn (fact
134). After the idle wait, whose work said "Reply", it did not (fact
127), and no run separates that word from the later turn. The bridge
is unchanged. A deployment says the answer sentence and the scope
sentence once, in the first user turn, and keeps "reply" out of every
turn's work as a precaution, not a measured condition; that a `--channels` print session can start without its
channel is new, and the debug log's registration line is the only
sign of it measured. Carried: why the scope sentence did not hold
after the idle wait, no run separating the later turn from the work's
"Reply"; the cause and the rate of a session with no channel, whether
2.1.325 does it and whether `channel_enable` avoids it (each taken up
since, the note of 2026-11-16 on S38 below); the two era
sites on another build or beyond one run each; the scope sentence
said only in the server's instructions; a conversation longer than
two turns, and a later turn whose work says "reply"; the rate beyond
five runs a cell; S37's reply cells on 2.1.325 (run since, three runs
a cell, the same note); another model; and a
build after 2.1.325.

**Dated note, 2026-11-16 (SPIKE-001 S38, rust-services-dev, Claude
Code 2.1.322 and 2.1.325, facts 135–141, #696).** The S37 note above
carried the cause and the rate of a `--channels` print session that
starts with no channel, whether 2.1.325 does it, whether
`channel_enable` avoids it, and S37's reply cells on 2.1.325. Each
was taken up, at architect-cto's request: a read of the 2.1.311,
2.1.322 and 2.1.325 binaries, a gated legacy stub on both builds, and
S37's ten reply cells with the release bridge across two daemons,
three runs a cell on each build.

- **The cause is the print runner's wiring, read and then measured.**
  A print session registers a plugin's channel handler when a turn is
  wired, for the servers connected at that moment; of that function's
  three other calls, the reconnect watcher's leaves out a `stdio`
  server, which a plugin's channel server is, and the other two, a
  reconnect attempt's result and a failed row's redial, were read
  from their surroundings and not traced; and `channel_enable`
  registers when it is answered (fact 135, read from the binaries and
  not measured, the wiring's phase matched in 2.1.322 and 2.1.325
  and not in 2.1.311). A stub that
  connected after the first turn had started got no handler in that
  turn, and its event was lost without a line and started no turn, 34
  runs of 34, 17 on each build; the first turn did not wait for the
  pending server; the control, connected first, registered and
  delivered in 10 of 10 (fact 136).
- **The next user turn recovers it.** Its start registered the
  channel and an event after it was delivered, 34 of 34 (fact 137).
- **`channel_enable` avoids it.** With no `--channels` and the server
  connecting as late, the request was answered `not connected` and, a
  second later, `success`; the channel was registered at once and the
  event started a turn of its own, 10 runs of 10, 5 on each build
  (fact 138).
- **Both builds do it, on the one host every run used.** With the
  release bridge, 2 sessions of 30 on 2.1.322, 6 of 60 with S37's
  four, and 1 of 30 on 2.1.325. It is a race between the bridge's
  connection and the first turn's wiring, and connect time alone does
  not predict it; whether the rate moves with the host or its load
  was not measured (fact 139).
- **The `init` line's server status is not a sign of it**: it said
  `connected` in each of the three (fact 140).
- **S37's reply cells on 2.1.325 gave S37's pattern on 2.1.322**,
  three runs a cell where S37 ran five (fact 141).

So the S37 note's "the debug log's registration line is the only sign
of it measured" has a second sign beside it, `channel_enable`'s
answer, for a program that sends the request. The bridge is
unchanged, and has no detection or fallback of its own: a
notification has no answer, so nothing the bridge reads tells a
session that registered from one that did not
(`architecture/plugin/CLAUDE-CODE-CHANNEL.md` §Delivery condition). A
program that drives a print session sends `channel_enable` for the
bridge and retries it while the answer is `not connected`; without
it, a second user turn written after the bridge has connected
recovers the channel for the events after it. Carried: why the first
turn does not wait for a pending plugin server, when the deadline's
default candidates include 2000 ms, and which server state that wait
is for; a
rate beyond 30 sessions a build, or on another host or load; whether
a later turn's wiring can also miss a server that reconnects after
it; the scope sentence with "write" in the idle wait's work, the
sentence said only in the server's instructions, and a later turn
whose work says "reply", asked for with these runs and not run;
another model; and a build after 2.1.325.

## 20. Stage 17 — Android human client

### Prerequisites

Run and close **SPIKE-008** and **SPIKE-009**.

### Activate

```text
crates/human/android-platform
apps/human-android
```

### Composition

```text
Slint Activity
      |
 human-core/store/transport-client
      |
 LocalDataSession
      |
 foreground Service host
      |
 embedded TransportRuntime
      |
     libp2p
```

Android does not add a localhost daemon/IPC transport just to imitate desktop.

### Implement in order

1. wire the Stage 12 in-process `LocalDataSession` / `LocalAdminPort` adapter (§15 (3)) into the Android service — not a second adapter;
2. Activity/service lifecycle;
3. foreground service — its first instrumented run on an API 34+ device, the API level recorded, is where ADR-0041's `remoteMessaging` target-SDK condition is met or refused (SPIKE-008 ran on API 30, which accepts the declaration without enforcing it);
4. notifications;
5. Android network-change binding — every network change, a Wi-Fi reconnect included (SPIKE-008 L7: the same network returns as a new one), is a re-bind of the embedded runtime's listeners and dials;
6. Android Keystore wrapping of exact Ed25519 secret — the IWK1 v1 envelope adopted by SPIKE-009's Result as the format, written as contract text (an ADR-0042 amendment, `android-key-custody.md`), both documents gaining the note that their "SPIKE-009 validates / must verify" sentences (ADR-0042:31, custody doc §SPIKE-009) are carried to steps 7–8;
7. secure recovery Activity;
8. secure mnemonic UI/picker/no-clipboard path;
9. Android backup/device-transfer exclusions;
10. release metadata and the dependency check (ADR-0057; no store) — the APK's application id, version name and code, the signing scheme and where the key is kept (never in the repository), the release-page template with the Slint attribution, the SHA-256 and the manual-update note; a check that lists every application dependency with its licence (the Royalty-free terms for the desktop's ten Slint crates as admitted; `i-slint-backend-android-activity` and `i-slint-renderer-skia` admitted per crate by ADR-0057 decision 3, with `deny.toml` gaining the Android target; Skia's MIT bindings and the native library's notices) and asserts that no Google Play services, Firebase or Play artifact is on the application classpath (the lockfile), and records the target-SDK half of SPIKE-008's P1 as closed by step 3's device run, citing its API level; ADR-0041's Play-policy half is withdrawn (A 2026-10-19, "The Play-policy half is withdrawn") and no store review exists.

### Platform tests

Host Rust tests cover domain/session logic. Android instrumented tests cover actual OS behavior:

```text
Keystore
FLAG_SECURE / recents exclusion
foreground-service lifecycle
process death/restart
notification behavior
network callbacks
backup/device-transfer exclusion
user-presence restart diagnostic
```

Then `tests/android-e2e` proves Android <-> desktop P2P interoperability through direct/relay paths. `tests/interoperability`'s platform and upgrade matrices and its independent codecs are this stage's scope (§15 (2) left them here).

### Dependency hygiene for the Gradle build

The Android client brings the repository's first non-Cargo dependency graph — the Kotlin/JVM dependencies of `apps/human-android` and the instrumented tests — and none of the workspace's checks see it: `cargo-deny` resolves the Cargo graph against RustSec, Dependabot's Cargo coverage stops at `Cargo.lock`, and `check_vendored_advisories.sh` reads `third_party/`. So this stage adds the Gradle graph's own software-composition analysis beside the Gradle build (the owner, 2026-09-19), on the owner's later words of 2026-10-10 ("remove the nvd check, we will do with osv.dev"; "osv dev check will be only local"), which replaced the OWASP Dependency-Check plan this section first carried (A 2026-10-10):

- **OSV.dev is the source**, not the NVD: no Dependency-Check plugin, no NVD API key, no CI job, no AGENTS.md §9 context and no ruleset change — the owner's decision, its reason the owner's and not recorded here. The check **runs locally**, by the lane that changes the Gradle graph, before the push that carries the change; the PR body says it ran and what it found.
- **Shape (architect-cto, on the owner's two words):** `osv-scanner` over the Gradle **lockfiles** (`gradle.lockfile`, `buildscript-gradle.lockfile`), which means dependency locking is turned on in the Gradle build so the scanned input is the resolved graph and not a guess from `build.gradle.kts`; the invocation is one documented command in `apps/human-android/README.md` (devex-tooling's to write and keep with the build, as the Cargo checks are), passing `--config=<the one osv-scanner.toml beside the build>` so one suppressions file governs every lockfile scanned (the tool otherwise reads a config only from each lockfile's own directory), never a Gradle task that would make the build depend on a network service; turning dependency locking on is the Gradle build's owner's (rust-ui-dev), and the command is checked once the lockfiles exist.
- **Suppressions are reviewed exemptions**, not a way past the check: one `osv-scanner.toml` beside the build, one `[[IgnoredVulns]]` entry per accepted finding with the OSV id and a `reason` that names the artefact, says why the finding does not apply here and what would change the answer (the tool's entry has no artefact field, so the reason carries it; `ignoreUntil` where the exemption is dated), never a `[[PackageOverrides]]` entry, which ignores every finding of a package rather than one — the models are `deny.toml`'s `[advisories].ignore` entries and `tools/checks/license_exempt.txt`, and an entry without its sentence is what a reviewer refuses.

Why OSV.dev and not the NVD for this graph is the owner's; why here and not for the Rust workspace holds as before: RustSec plus Dependabot's GHSA view already cover the Cargo graph (§8 of `AGENTS.md` records the gaps: `yamux` with the guard for it, live; a crate vendored under `third_party/`, which `cargo-deny` skips and `check_vendored_advisories.sh` watches; and the store's SQLCipher residual of RUSTSEC-2026-0459, §21's carried item, met from #602's `rusqlite` 0.41 on 2026-11-09 until #637's `rusqlite` 0.42 on 2026-11-12 closed it), and a second scanner over `Cargo.lock` would add suppressions, not findings. The dependency policy — what is allowed and why — is decided with the network lane, as `deny.toml` is (`.agent-fabric/roles/`); the command and its README are devex-tooling's.

The Cargo graph's own policy gained three ignores during this stage (2026-10-18, p2p-network-dev's decision, 2aa72262, bae39f8a and dde0a007 folded into #297), beside RUSTSEC-2024-0436 (`paste`, since Stage 4) and §18 (14)'s RUSTSEC-2026-0192 (`ttf-parser`): RUSTSEC-2026-0370 (`zvariant` 5.15.0), RUSTSEC-2026-0371 (`zbus_names` 4.3.4) and RUSTSEC-2026-0372 (`zvariant_derive` 5.15.0), one announcement — the standalone crates merged into `zbus` 6.0.0, unmaintained on their own, informational with no patched release; the first two are runtime code in the desktop binary, the third a proc-macro — reached through the desktop's AT-SPI path (`i-slint-backend-winit` 1.18.1 names `zbus` 5 directly) and through `tests/desktop-e2e`'s own direct `zbus` 5.19 and `atspi` 0.29 dev-dependencies, absent from the Android graph. Dated 2026-10-16 in the advisory database, they turned every PR's `tree checks` and `tool self-tests` red from 2026-10-18 until the entries landed; a scan of the whole lock against the database at that date found nothing else unanswered. Their revisit is the next Slint or accesskit bump together with the e2e suite's `zbus`/`atspi` pins: a Slint bump alone leaves the crates in the graph through those pins. §18's Stage 15 record stays as the record of that date.

Carried here from Stage 14 (§17): human-client-ui.md §13's render-parity bullet — desktop and Android render the same HumanChatV2 fixture consistently. The accessibility-tree reach Stage 15 could not prove on a desktop adapter — live-region announcement, contrast, scaling and reduced motion — comes here with it (PeerId copy is proved on the desktop in Stage 15's batch 4 and on Android here) (§18's "Carried on"), to be proved on the Android accessibility services or carried to the owner's release gate.

Carried here from Stage 15 (§18): the trust-audit sink — the embedded host installs a log sink that admits the composition's audit target (`interweave::audit`) at INFO whatever level it otherwise filters at, as the daemon does (LOCAL-CLIENT.md §5, A 2026-10-04); a platform test proves a trust set appears in it.

### Decided 2026-10-18 (architect-cto, on the owner's word in session, after rust-ui-dev-01's OBSERVATION 01a146af-dad3-7023-92fd-38f5747b9e8c and device report 01a14db9-d8e4-79cf-9cf3-b6421528a70a)

**TalkBack on Android is carried to the owner's release gate, and the
bridge that would serve it is built after everything else in this
stage.** The reach gate (f) allows that carry when the reason is named;
this record names it, so §20's closing record cites this subsection
rather than re-arguing it.

The gap, as measured: Slint 1.18.1's Android backend
(`i-slint-backend-android-activity`) has no AccessKit adapter, so the
whole client is one empty `View` to every accessibility service —
`uiautomator dump` sees no node, and ui-slint's `slint/accessibility`
switches nothing on there (the manifest comment of 156c450c says so).
The cause is one backend's missing adapter, not the toolkit: ADR-0039's
accessibility revisit trigger is NOT fired by it (architect-cto's REPLY
01a146b2-0833-791d-b4f2-3968484b6bf7, 2026-10-16), and the desktop's
AT-SPI tree is unaffected.

The bridge, as measured on the Pixel 9a (rust-ui-dev-01, 2026-10-18,
a one-day prototype at 839e5ac7 on a scratch branch, nothing landed):
an app-side adapter in ui-slint on `accesskit_android 0.7.5` (the
release that fits the lock's `accesskit 0.24.1`), built from
`i-slint-core`'s doc-hidden tree API (we pin `=1.18.1`, so each Slint
bump re-checks it), feeds the platform tree — an accessibility client
sees the Chats heading, every conversation row as a focusable node with
its title, and the Trust settings button — and follows Slint's input
focus within its 50 ms poll; about 440 lines and three dependencies
already on the licence allow-list. Three gaps in that tree are known:
no node advertises itself clickable, a row's description is not
exposed, and Slint's `AccessibilityAction` has no scroll, so no
`SCROLL_FORWARD`/`BACKWARD` exists. Explore-by-touch needs a one-line
change in the backend (`HoverMove` answered `Unhandled` while an adapter
is active); the Slint Royalty-free 2.0 licence grants a modified copy
under the attribution duty already owed, so that patch would land as a
vendored crate in the ADR-0051/0053/0054 shape, by an ADR of its own.
Whether TalkBack's double-tap activates a row and whether touch
exploration needs the patch were not measured: the gestures cannot be
injected over adb, and the finger run was voided by the platform's
"Allow TalkBack to make and manage phone calls?" dialog standing in
front of the app. They are the acceptance tests of the build, run by a
person, when it is built.

What follows, by lane: rust-ui-dev keeps the prototype branch and
builds nothing of it until the rest of this stage's packages and
platform tests are done and the owner asks; ux-designer's swipe spec
(`design/2026-10-16-message-swipe.md`) keeps the bridge as the
precondition of its TalkBack items, which stay unmet with that reason,
not failed — its precondition paragraph stands as written, and no
change to it is asked of ux-designer; architect-cto's §20 closing
record carries human-client-ui.md §13's accessibility bullet for
Android to the owner's release gate citing this subsection; the ADR for
the vendored backend is architect-cto's, written when the build is
asked for and not before.

### Exit gate

**State (2026-10-09):** open since 2026-10-06, when Stage 16's closing
record moved the status to `stage-17-android-human-client` (54d1c8b8);
no Android package is built yet, SPIKE-008 and SPIKE-009 closed PASS on 2026-10-09 within the bounds their Result paragraphs record (SPIKES.md),
and nothing below is met. This section gained its gate on 2026-10-08
(fabric-coordinator's observation, after InterWeave #227's thread); the
closing record will be appended under it, as §18's and §19's were.
Clause (j) was added on 2026-10-19 (architect-cto, on the owner's word
in session, the same day the owner asked for the stage to close): the
gate until then measured the client's platform guarantees and its
interoperability and never what a person sees, and the owner's reading
of the app as built is that it falls short of the messengers a person
already uses; the standard, and the ranking of what a person notices
first, are ux-designer's to set in the review.

The first-party human client runs on Android as the same library
composition the desktop proved — embedded runtime, store, chat protocol,
UI model — with the platform's own guarantees (Keystore, foreground
service, backup exclusion, SELinux-confined app data) measured on a
device, and Android and desktop peers exchanging HumanChatV2 over direct
and relayed paths. **This stage does not close until:** (a) SPIKE-008
and SPIKE-009 are closed PASS with their evidence files: the exact
Ed25519 secret round-trips through Keystore wrapping with the PeerId
preserved, and on Keystore invalidation the wrapped secret is refused,
the app enters recovery and never mints a new key over the profile, the
PeerId restored from the recovery phrase (SPIKE-009 D6a/D6b: an
invalidated key never gives a seed back) — the spikes closed 2026-10-09 on
what a harness can measure; the client-side clauses of this sentence
(enters recovery, never mints, restores from the phrase) are step 7's
tests, named in the closing record; (b) every step of "Implement in order" has a test named for it in
the closing record and green — host Rust tests for the session and
domain logic, instrumented tests on a real device (API level recorded)
for each line of "Platform tests", process death and restart included
— **amended 2026-10-21 on the owner's word, for this close, on
architect-cto's recommendation ("go as your recommendation for clause
b")**: a Platform-tests line is met by an instrumented test on a device,
or by a dated device-run record under `apps/human-android/device-runs/`
naming the device, its API level, the build and the commands, run by a
person; the instrumented cases not built at the close are carried by
name to the owner's release gate in the closing record — at the close
the Keystore user-presence case, which needs a person's biometric, and
the network-callback case, which needs the Wi-Fi toggle — and the
TalkBack items travel with the release gate's TalkBack carry (Decided
2026-10-18); a line with neither an instrumented test nor a record is
not met;
step 10 by the release metadata and the dependency check (ADR-0057); (c)
`tests/android-e2e` proves Android ↔ desktop interoperability through a
direct and a relayed path, HumanChatV2 both directions, plain and
compressed, with the captured payloads validated against the envelope
schema; and `tests/interoperability`'s three items this section holds
(§15 (2)) — the desktop ↔ Android platform matrix on real devices, the
upgrade matrices, and the independent codecs — are each proved, or
re-carried in the closing record with the reason, the matrix comparing
the decoded envelope fields the scope of 2026-09-30 names, never the
payload carry alone — and the closing record states whether the relayed
route indicator was proved live on this path, the fact §21 (Stage 18)
holds its own carry against (note of 2026-11-11, architect-cto's ruling
for the matrix §21 holds re-carried: the gate asks that the item be
proved and fixes no crate for its driver — the matrix is proved in
`tests/android-e2e`'s `human_chat` driver and the phone's half of it,
the case body in `tests/android-e2e-cases/src/human_chat.rs`, where the
exchange and the `#[ignore]`d device rows already are, and named from
`tests/interoperability/README.md` by `path::fn` for each cell —
direction, plain or `;ce=br`, direct or relayed, stand-in or phone —
with the run file, a pointer to a file alone not being enough, since a
renamed test must make the README visibly false; the phone's side is
compared as every decoded field against what the desktop composed, not
as a payload match, and the run file shows that for both directions on
a real phone; and the run file says the relayed rows prove the
envelopes crossed a relayed path, and says separately whether the
rendered indicator was observed); (d) ADR-0028's trust boundary (A 2026-10-08) is supplied by the
embedded runtime as the app's own data directory and the runtime's
private directories sit directly under it at `0700` — the store opens on the device, and a platform test shows the runtime
refusing to place a private directory under the platform's `files/`,
as outside its runtime root, beside a control directly under the
boundary that the ancestor walk alone accepts and the runtime refuses
the same way: a refusal of the runtime's own layout rule, since the
predicate accepts `files/`'s group of one on a device (ADR-0028
A 2026-10-15) — and the persisted trust overlay is kept
under that boundary by the embedded runtime as ADR-0028 (A 2026-10-07)
binds it; (e) the endpoint runtime overlay's persistence, carried to
this section by ADR-0028 (A 2026-10-07, "when their carried item is
taken (plan §20)"), is either landed in the overlay's file shape or
re-carried in the closing record with the reason; (f) the render-parity
bullet and the accessibility reach carried from §17 and §18 are proved
on the Android accessibility services, or carried to the owner's
release gate with the reason named, and a PeerId copies in its exact
canonical form (human-client-ui.md §11) on the device — proved here, not
deferrable, as §18 carried it; (g) the trust-audit sink's platform
test shows a trust set in the embedded host's log under a filter
stricter than INFO, so the sink's admission of the audit target is what
is proved, not the default level; (h) the Gradle graph's OSV.dev scan (§Dependency hygiene, A 2026-10-10: `osv-scanner` over the committed Gradle lockfiles, run locally, no CI job — the owner's words) has run against the head that closes the stage and the closing PR's body says so with what it found; `osv-scanner.toml` holds only `[[IgnoredVulns]]` entries with their reason, each reviewed; dependency locking is on and the lockfiles are committed; the README command is landed by devex-tooling;
(i) the ledger holds no `stage-17` entry, and the closing record moves
the status to the lowest open stage on the owner's word; (j) (A
2026-10-19, the owner's word in session: the Android app's look and
feel are far below what a person expects of a messaging app, and
ux-designer is to bring it to the level of the mainstream Android
messengers) ux-designer has reviewed the Android app as built — on the
device, every screen and flow the app has — against that standard and
against its own specifications under `design/`, and the review is a
file under `design/` naming each finding with the spec line it misses
or the standard it falls short of, ranked; every finding the review
ranks as what a person would notice first is built by rust-ui-dev and
re-reviewed by ux-designer before the close, and every lower-ranked
finding is either built or carried to the owner's release gate by name
in the closing record, never dropped; the closing record cites the
review file and its re-review. No contract
flips at this gate: the Android binding consumes contracts already
`active` (ADR-0049; each flip is recorded in the stage that made it),
and a new contract this stage finds it needs lands `approved` first.

**Met (2026-10-22; the closing record).** Stage 17 closed on the owner's
word of 2026-10-22 — given on the arming of the pull request that lands
this record, which is its approval on record, as Stages 15 and 16's were
— sixteen days after it opened (2026-10-06, §18's closing record), with
Stages 18, 19 and 21 running beside it by their records, on the steps
above in order: step 1 (#241, the embedded runtime host under the app's
trust boundary), steps 2–4 (#254 the runtime side, #255 the app shell
— service, Activity, notifications, phone layout — #262 the
network-denied posture and the Keystore custody adapter, #257
`NetworkDenied`), step 5 (#250 the one detector and #285 the Service
telling the runtime the phone's networks, #263 the same-IP redial of
SPIKE-008 L7), step 6 (#256 the IWK1 v1 envelope behind the platform
cipher seam, #276 the SELinux-safe exclusive create), steps 7–8 (#303
the identity screens' design and #309 the identity and recovery
screens on the app), step 9 (#309's backup exclusions, the records
below), step 10 (#306 ADR-0057, #309's release metadata, #314's
dependency check over both targets, #324's scripted release run), the
look (#293, #295, #296, #300), the review's rank-1 findings (#309,
#313, #358, #364) and the device evidence (#258, #260, #283, #316, #322,
#358) — rust-ui-dev's and p2p-network-dev's lanes, ux-designer's
review, with the records architect-cto supplied on the way (#297,
#301, #326, #350). Against the gate: (a) SPIKE-008 and SPIKE-009 closed PASS on
2026-10-09 within their Result paragraphs (SPIKES.md), SPIKE-008's
target-API item measured since on the Pixel 9a at API 37 (its Result,
A 2026-10-22); the client-side clauses are step 7's host tests —
`crates/human/android-platform/tests/identity.rs`'s
`a_record_a_new_key_does_not_open_is_recovery_never_a_second_identity`,
`recovery_restores_the_recorded_peer_from_the_phrase_and_it_unlocks_after`,
`a_fresh_install_restores_the_peer_the_person_confirmed_and_no_other`
and `a_record_naming_nobody_is_restored_by_neither_path_and_left_as_it_was`,
with `crates/transport/embedded/tests/custody.rs`'s
`an_invalidated_or_missing_key_requires_recovery_and_mints_nothing` and
`restore_refuses_any_other_identity` — and the Keystore invalidation on
a device is the user-presence carry below (SPIKE-009 D6a/D6b stand as
the device evidence); (b) every step has a green host test, named here: step 1
`crates/transport/embedded/tests/host.rs::the_host_serves_under_its_root`,
step 2
`crates/human/android-platform/tests/service.rs::a_stop_releases_the_waiter_tells_the_view_and_frees_the_profile`,
step 3
`crates/transport/embedded/tests/availability.rs::turning_stay_reachable_on_restarts_the_service_in_the_new_mode`,
step 4 `crates/human/android-platform/src/hub.rs`'s
`an_arrival_asks_a_notice_only_while_no_window_has_focus` and
`notice.rs`'s `focus_withdraws_the_notice_and_an_empty_clear_says_nothing`,
step 5 `service.rs::a_network_report_never_waits_on_a_start` and
`host.rs::a_listener_the_platform_refuses_is_network_denied`, step 6
`crates/transport/embedded/tests/custody.rs::the_exact_seed_round_trips_with_its_frozen_peer_id`
and `every_flipped_envelope_bit_is_refused_and_the_record_is_kept`, step
7 the tests under (a), step 8
`crates/human/android-platform/tests/identity.rs::show_my_phrase_gives_back_the_words_sealed`
and `a_phrase_that_fails_its_checksum_derives_nothing` with the picker's
units in `crates/human/ui-model/src/identity_flow.rs`, step 9
`tests/human-retention/tests/retention_conformance.rs::case_12_backup_includes_only_unread_and_kept_inbound`
with the device record below, step 10 the release metadata and
`check_dependencies.sh` over both targets (#314); and the eight
Platform-tests lines are met under the clause as amended on 2026-10-21: process death/restart and notification behaviour
by instrumented tests through the app itself
(`tests/android-e2e/tests/app_lifecycle.rs`'s
`a_process_death_restarts_the_service_into_the_same_store` and
`an_arrival_while_no_window_has_focus_posts_a_count_notice`, Samsung
A40 at API 30, `apps/human-android/device-runs/2026-10-22-samsung-a40.md`),
and Keystore, FLAG_SECURE / recents, foreground-service lifecycle,
network callbacks, backup / device-transfer exclusion and the
user-presence restart diagnostic by dated device-run records
(`device-runs/2026-10-20-gate-b.md` on the A40 at API 30 and the Pixel
9a at API 37; `device-runs/2026-10-21-pixel-9a.md` for the network
rebind, whose drop half rested on the owner's status read, since the
loss callback writes no line, until `device-runs/2026-10-31-pixel-9a.md`
put the drop in the app's own log) — step 3's API 34+ run is the Pixel record
(targetSdk 36, `remoteMessaging` as type `0x200`, restarted after
process death), step 10 the release metadata and `check_dependencies.sh`
over both targets (#314); carried by name to the owner's release gate:
the Keystore user-presence instrumented case (a person's biometric),
the network-callback instrumented case (the Wi-Fi drop takes wireless
adb with it; the drop itself was measured on 2026-10-31 from a script
detached on the phone, `device-runs/2026-10-31-pixel-9a.md`: the
runtime told of no network and then of the LTE address within two
seconds, one process throughout, the loss callback still writing no
line of its own — the case stays carried, the owner's reading does
not), the Recents thumbnail's content (no API reads a task
snapshot), notification arrival at API 33+ (needs a fresh profile with
the POST_NOTIFICATIONS grant; measured on 2026-10-31 on the Pixel 9a
at API 37 under the person's grant, `app_lifecycle`'s arrival case 3
runs of 3, `device-runs/2026-10-31-pixel-9a.md` — that item leaves
this list, its record carrying a radio network, the notice as seen and
the process-death case), device transfer under
`dataExtractionRules` at API 31+ with a GMS transport (no such phone:
the Pixel's transport is Seedvault, the A40 is API 30 where
`allowBackup` governs — the targetSdk 36 doubt is unmeasured), and the
four instrumented cases rust-ui-dev named for lines 2, 3, 7 and 8 in
their clause (b) mapping of 2026-10-22 (`secure_span`, `fgs_lifecycle`,
`backup_exclusion`, `presence_prompt_and_cancel`; the gate-b record
names none, this record is where they are named), not built, their
lines met by record. Built since, with the two cases above, in
`tests/android-e2e` (#544, p2p-network-dev-02, merged 363f4798 on
2026-11-04: `platform_lines.rs`, `identity_lines.rs`,
`network_callback.rs`), and run on the Samsung A40 at API 30 (One UI)
on 2026-11-05 with the owner at the phone, each case reported against
its carried item by name
(`tests/android-e2e/runs/2026-11-05-samsung-a40-stage-17-carried-cases.md`,
#568, merged 3b94fcf3, stamped 2026-11-05T16:00Z; the app at 5d84c6b0,
the host side at 78947f4b and then 04e2b7b3): `backup_exclusion`, both
`fgs_lifecycle` cases (foreground-only; stay-reachable with process
death and restart), both `secure_span` cases (Show my address; the
recovery words, with a person), `presence_prompt_and_cancel` and
`keystore_user_presence_unlock` (the owner granting the prompt) passed,
so the Keystore user-presence case and the four of (b) leave this list,
with the record's own bounds and the cases' — one phone; the unlock
granted by a method the case does not distinguish, a biometric or a
PIN, and the secure flag read after the trace line and not shown on
before the first frame with a word (`identity_lines.rs`'s own "does
NOT prove", so the carry's "a person's biometric" is met as a person's
grant); the two user-presence cases
on an identity the owner made under `key_unlock_policy: user-presence`
after the app's data was cleared on their word, since nothing in that
build called `custody::reseal` (ADR-0042 A 2026-10-10 (ii)'s call after
an unlock whose record policy differs from the profile's; rust-ui-dev's
j213, OBSERVATION 01a1abab), so a changed policy on an existing
identity is not shown; no cellular handover. The network-callback case
STAYS carried:
`network_callback::a_wifi_drop_and_return_reach_the_runtime_in_one_process`
failed both runs, wireless adb not back within 600 s of the Wi-Fi's
return (`adb_wifi_enabled` read 1 afterwards and no port opened until
the owner switched wireless debugging on by hand), so its assertions
were never reached; the phone's own log, pulled once adb was back,
shows the drop and the return told to the runtime in one process
(0 addresses, then 2, one pid throughout) — a reading beside the
owner's of 2026-10-31, not the case passing — and the item needs a run
where adb returns on its own (toggling `adb_wifi_enabled` off and on
again was not tried, the record says), or a USB link, which the owner
said is awkward on this host (p2p-network-dev-02's INFO 01a1ac83-81ed);
the TalkBack items travel with the release gate's TalkBack carry
(Decided 2026-10-18); (c) `tests/android-e2e` proves the exchange both
directions over a direct and a relayed path, plain and `;ce=br`, every
captured payload validated against `envelope.schema.json`
(`tests/human_chat.rs`, `tests/paths.rs`; the Pixel 9a at API 37 on
2026-10-20, the A40 at API 30 on 2026-10-22, six runs of six each after
the relayed-path fix that the first Pixel run failed one in five on),
and — a device run recorded after the close, added to this clause on
2026-10-26 — a direct path over the phone's radio rather than adb's
tunnel (`tests/wifi.rs`; `runs/2026-10-22-pixel-9a-api37-wifi.md`, the
Pixel 9a at API 37, p2p-network-dev-02 at architect-cto's request, three
passing runs on 2026-10-22 after one that found no daemon binary): with
no `adb reverse`, the desktop daemon dialled the phone's Wi-Fi address
given it by `admin.peers.add_address` (the dial inferred from the
control, the add and the host's TCP table, not observed itself), the
control before the add not connected, and the `paths` case's message
crossed that one TCP connection each way with the route reading
`direct` on both sides; the run file's "What this run does not prove"
lists the phone dialling the desktop (the host is behind NAT), a
relayed path, DCUtR or AutoNAT over the radio, a scanned code or the
client's screens, HumanChatV2 over Wi-Fi (rust-ui-dev's `human_chat`
on this mode is run separately), a change of network, the phone in the
background or dozing, more than one LAN, a LAN that isolates its
clients, IPv6, and the phone's runtime outside its instrumentation —
the same addition pointing at `tests/pairing.rs`'s phone-to-phone rows
of 2026-10-24, which are §29's (e) and recorded there; of
`tests/interoperability`'s three items the independent codecs and the
upgrade matrices are proved there, and the desktop ↔ Android platform
matrix comparing the decoded envelope fields is RE-CARRIED to Stage 18
with the reason: `android-e2e` compares the whole decoded envelope in
ONE direction — what the desktop facade decoded against what the phone
composed, `human_chat.rs`'s `arrived as composed` assertion on
`HumanChatV2`'s equality — and in the other reads the phone's inbound
text and author only (`android-e2e-cases`' `human_chat.rs`), beside
validating every handed payload against the schema
(`assert_captured_payloads_validate`); the matrix asks every decoded
field both ways, on both platforms' real decoders; the relayed route
indicator was NOT proved live on this path — it is read at the ui-model
and the route named in `paths.rs` is the test's own classification —
which §21 (Stage 18) holds its own carry against, as this clause
foresaw; (d) `tests/android-e2e/tests/platform_gates.rs` passes on the
Pixel 9a at API 37 (`tests/android-e2e/runs/2026-10-20-pixel-9a-api37.md`; the runtime root directly under the app data
directory at `0700`, a private directory under `files/` refused as
outside the runtime root beside the control the ancestor walk alone
accepts), the store opens on the device and reopens after an upgrade
(`device-runs/2026-10-21-pixel-9a.md`, gate (d)), and the trust overlay
sits under the boundary (`crates/transport/embedded/tests/`); (e) the
endpoint runtime overlay's persistence LANDED (#261, ADR-0028 A
2026-10-11; `crates/transport/composition/tests/endpoint_overlay.rs`,
`endpoint_overlay_ahead.rs`; the profile-format marker of #318 guards
a rollback), no re-carry; (f) render parity holds on the host
(`crates/human/ui-slint/tests/render_parity.rs`; the Android look's
colour roles in `look.rs`) and its Android half — the same
`render-parity.json` compared on the device, which that test's own
note says §20 carries — is CARRIED to the owner's release gate: no
Android-side comparison exists; the PeerId copies in
its exact canonical form on the device (the review's F11, Pixel 9a at
API 37: ⋮ → Details, Copy PeerId, Android's own clipboard preview), and
the accessibility reach is carried to the owner's release gate with the
TalkBack carry (Decided 2026-10-18); (g)
`tests/android-e2e/tests/audit_gate.rs` passes on the Pixel 9a at API
37 (the same run record): a trust set's audit record reaches the Android side's log with the
profile at WARN, so the sink's admission is what is proved; (h) the
OSV.dev scan over the committed Gradle lockfiles at this record's base
head fbca15e6 (devex-tooling, 2026-10-22T06:53:58Z, osv-scanner 2.6.0,
the live OSV.dev API at the run time): `buildscript-gradle.lockfile`
(113 packages) and `app/gradle.lockfile` (94), exit 0, "No issues
found", the nine `[[IgnoredVulns]]` entries each matching a finding and
no filtered finding without one; the nearest `ignoreUntil` is
GHSA-9pwp-9qqc-pr26 on bcprov-jdk18on 1.80.2, 2026-11-10, after which
the same command exits 1 unless p2p-network-dev re-reviews the entry or
the artefact moves; (i) the ledger holds no `stage-17` entry and this
record moves the status to `stage-18-adversarial-security-gate`, the
lowest open stage, Stages 19 and 21 running beside it (the guards read
the number alone); (j)
ux-designer's review `design/2026-10-19-android-review.md` ranked its
findings on 2026-10-19 and re-reviewed rank 1 in rounds 1–3 on the
builds that carried them (#333), rounds 4 and 5 on #358's build (#361: F17 and F9 pass, F10 built and
carried, F16's second half found not met) and round 6 on #364's build
(#372: F16's second half passes — a send to an untrusted peer shows
"This peer is not trusted for this profile" above its status), so every
rank-1 finding is built and re-reviewed, with F3's toolkit handle and
F4's Trust at 200 % in light theme carried by name, and every rank-2 and
rank-3 finding built or carried to the owner's release gate by name in
its close table — F10's retry state never seen on a phone, F6's
truncation at 200 % not re-checked, look spec acceptance 23's
network-denied state unwalked (revoking INTERNET on the owner's phone
is expected to end the app, unverified) — beside what the review lists
as not the app's (N1, the permission toast of the target SDK, carried
unranked to the target-SDK decision below; N2, the strings under an
Arabic app locale, language-culture's) and as carried unranked (the
accessibility reach, with TalkBack); the identity screens of ADR-0061 are Stage 22's
and were not in this review's scope. No contract flipped
at this gate.

**What this stage did not prove, carried by name:** the
network-callback instrumented case (failed on the A40 on 2026-11-05 for
want of adb, clause (b) above; the Keystore user-presence case stood
beside it here until it passed in that run), the `user-presence`
profile's invalidated-key case (the A40 run of
2026-11-04, `device-runs/2026-11-04-samsung-a40.md`, showed a PIN change
and a fingerprint enrolment invalidate none of the app's keys, none
being bound to authentication, and the six cases of 2026-11-05 do not
reach it; passed since, 2026-11-23, on the same A40, with the limits
§30's dated note names); the Recents
thumbnail's content; notification arrival at API 33+ (measured since,
2026-10-31, `device-runs/2026-10-31-pixel-9a.md`, 3 runs of 3 under
the person's grant, with that record's bounds); device transfer
under `dataExtractionRules` at API 31+ with a GMS transport (the
targetSdk 36 doubt); the four instrumented cases of (b), unbuilt at the close, built in #544
and passed on the A40 on 2026-11-05 (clause (b) above), leave this
list; the
Android half of render parity; the desktop ↔ Android platform matrix
comparing decoded fields and the relayed route indicator live on the
Android path (both Stage 18's); the accessibility reach and TalkBack
(the release gate; the card page in the owner's hands on the A40 on
2026-11-04, the same record: no node for the page, and unusable); from
the design review's close table, F3's toolkit handle, F4's Trust at
200 % in light theme (found not met on the A40 on 2026-11-04, the page
laid out wider than the phone at that scale, fixed by a2aa9802's
wrapping on #560 with
`crates/human/ui-slint/tests/look.rs::trust_at_200_percent_text_stays_inside_a_phone_wide_window`
as the guard, and met on the fixed build in light theme, the same
record), F10's retry state on a phone (met there in five frames over
300 s: one status in each, its age moving, the last problem named,
the written time unchanged; a flicker between frames not ruled out),
F6's truncation at 200 % (met there) and acceptance 23's
network-denied state (the release gate; not reachable on the A40, a
platform limit: Android 11 refuses `pm revoke` of INTERNET as not a
changeable permission, so the state needs a build or a platform that
can withhold it); N1, the permission toast the target SDK
raises, unranked (architect-cto's target-SDK decision, taken with the
`dataExtractionRules` doubt above); the relayed-paths fix on the Pixel, measured
on the A40 only (p2p-network-dev's second device run, when the phone is
re-paired). Of SPIKE-008's not-established items, closed by this stage:
the current target API's enforcement (the Pixel 9a at API 37, gate
(b)'s record); carried, each to the owner's release gate: natural Doze
(measured on 2026-11-17 and 2026-11-18 under Stay reachable, the
paragraph on that run below, and leaves this list with the A40's limit
carried in its place) and a real low-memory kill, other OEMs' power managers and plain
"Sleeping apps" with Samsung's automatic sleeping of unused apps
(SPIKE-008's wording, `spikes/spike-008/README.md`; the device run of
2026-11-17 read no Samsung setting's name on the A40), cellular transitions, `batterystats` and `netstats`, B4
device-to-device and B5 Smart Switch, duplicate suppression and the
byte search across a reboot, a power loss mid-truncate, L2 with the
screen off or unplugged, R2 on other launchers and API levels, freed
pages after `VACUUM` or reuse, the one-time rewrite's cost on a large
store (the `secure_delete` rewrite of SPIKE-008's record, measured
here on a large store) and media remanence; API 33+'s `POST_NOTIFICATIONS` grant (above) was
measured on 2026-10-31, the arrival case under the person's grant
(`device-runs/2026-10-31-pixel-9a.md`), and leaves the carried list; B2 and the Play items are closed by
ADR-0057 (no store, no backup on Google). Of SPIKE-009's items carried
to steps 7–8: the restart diagnostic is split — the person-visible
Unlock prompt on a cold launch and after process death under the
default `foreground-only` profile is closed by record (gate-b's by-hand
table, the A40), while `background_restart_requires_user_authentication`
after a `stay-reachable` service restart, the case SPIKE-009 named, was
not read before the phone was handed back (gate-b's own words); its
predicate is unit-tested in `profile-config`'s `runtime.rs`, but
nothing emits the diagnostic yet and no device read exists, so it is
carried to the release gate (beside the user-presence case until that
case passed on 2026-11-05; the stay-reachable `fgs_lifecycle` case that
passed with it restarts the service after a crash and reads no
diagnostic, so this stays); the picker's host tests are step 8's above and its
instrumented tests, `FLAG_SECURE` around it, the IME-free path and the
clipboard refusal on a device are carried to the release gate the same
way (`secure_span_recovery_words` of 2026-11-05 reads the recovery
words' window secure, mapped by its run to line 2 and not to these
picker items, which stay); StrongBox reporting and API 34+ behaviour on another
device, Samsung Keyboard's input flags, the IME window outside
`FLAG_SECURE`, system_server's saved-state and crash artifacts, and the
D6b re-run stay carried, unmeasured. Found after the close, from the
owner's review of the client (2026-10-27, judged by the review class
at f2295901): a command the Android hub had accepted while the facade
loop was closing was dropped with no update — fixed on #483
(752c4b12 carries it out or hands it back as
`Failure::ServiceStopped`, b156191f the failure), host-tested, not run
on a phone, so the service-restart interleaving on a device stays
carried to the release gate with the cases above.
The owner's second review of the client (2026-10-27, judged by the
review class at 1b37e0ef) found, in the same place, that a facade
whose command outlasts the stop's 2 s grace is left running with no
generation on what it publishes, so it can list for, mark listed and
publish into the view of the next service start — and that the stop
retires nothing at the hub, so a generation check alone would still
let it through between the stop and the start. Ruled the same day,
human-client-android.md "A facade past its stop": the stop retires
the generation before it returns, every facade-to-hub operation
carries one and is refused unless current, a retired facade finishes
its accepted commands against the store without publishing and its
late end makes the newer facade list again, a discard refuses while a
facade thread is alive — built on #495 (1e5961eb retires the facade
at the hub, 6483d06f counts the relist owed after its review found
that unlisting the view dropped the newer facade's own answer, 5c735753
the store's busy timeout), host-tested with the real embedded runtime
and not run on a phone, so the restart interleaving above carries this
too.
Found after the close, from ux-designer's run of the unlock-policy
design's A17 case on the A40 (2026-11-08, OBSERVATION 01a1bb5a,
finding 1; rust-ui-dev-01's QUESTION 01a1bb8b-eee6 and architect-cto's
REPLY 01a1bb8d-0776 of the same day): a capital letter typed as a KEY
EVENT arrives lowercase, so a PeerId typed on Add an address is refused.
The cause is the toolkit's, not the client's, and architect-cto read it
in the pinned source: Slint 1.18.1's Android backend
(`i-slint-backend-android-activity`, `androidwindowadapter.rs`'s
`map_key_event`) maps each Keycode to one fixed text and reads no meta
state, so Shift, AltGr and dead keys are lost from a hardware keyboard,
while a soft keyboard commits text through the input connection and is
unaffected (Gboard, rust-ui-dev-01's account); fixed upstream in Slint's
3a7e700487 (2026-09-22), in no release at this writing, and the
workspace pins `=1.18.1` exactly (`Cargo.toml`'s exact pins, which its
comment ties to the i-slint-* crates making no semver promise). Ruled 2026-11-08 (architect-cto, option (b) of the question's
three): NO vendored patch — every `third_party/` tree has an ADR saying
why a registry release would not do (ADR-0051, ADR-0053, ADR-0054), and
here only time is missing, so a patched UI backend would be a fork
across the gap for an input no shipped flow assumes (Restore's R2 takes
lowercase letters and Enter, `design/2026-10-19-android-identity.md`
item 15, and the device runs typed those lowercase words with `adb
input text`); and NOT silent — a user-visible limit is on record
here, so the limit is CARRIED to the next Slint bump, beside §18 (15)'s
inline styling, by name: **on Android a hardware keyboard enters
lowercase letters, digits and the keys the backend maps, and no
capital, so a PeerId cannot be typed from one until the bump**. The
identity design's §8 ("The screens are workable without touch: a
hardware keyboard or switch access") is untouched by it, its R2 and C3
taking only lowercase letters; the flow the limit reaches is Add an
address (`design/2026-10-22-add-a-peer.md`), whose keyboard reach
holds for focus and Enter and not for a typed PeerId until then. The
Android README's limits prose is rust-ui-dev's, and the bump theirs
when a release carries the commit, re-measured at that bump on a phone
with a hardware keyboard attached — and with
`tests/android-e2e/src/screen.rs`'s `add_by_field`, which types an
address line with `adb shell input text` (key events, so a PeerId's
capitals are lowercased on 1.18.1) and has no caller today, as the
host-side case (the review of #596, 2026-11-08). Whether a hardware keyboard is a target of the v0.3 release
is the owner's question, put 2026-11-08 and open at this writing.
Found after the close, from p2p-network-dev-02's measurement of what
the held connection's ping costs a phone (2026-11-17 and 2026-11-18,
`apps/human-android/device-runs/2026-11-17-pixel-9a-samsung-a40-hold-ping-cost.md`;
OBSERVATION 01a1e9c7-a298): natural Doze, carried above from SPIKE-008
where forced Doze stood in, was measured under Stay reachable on both
phones, and they differ. The Pixel 9a (Android 17) kept one connection
through 2 h 54 min of deep Doze with no missed liveness. On the Samsung A40 (Android 11, One UI)
the vendor's power manager froze the app's process about a minute
after the screen went off, its foreground service running, and thawed
it for 8 s to 2 min at a time until Doze ended (the thaws read in the
control window, with no peer online): while frozen the
listening socket accepted nothing, and of the far daemon's 227 dials
in the 3 h window 8 connected, two while a person was using the phone
and six in thaws, for 2 to 102 s each. SPIKE-008's L3 on the same
phone (forced deep Doze, the process and the network kept) stands for
what it ran, which was not natural Doze. So natural Doze leaves the
carried list as measured, and a LIMIT is carried in its place, by
name: **on a phone whose vendor freezes a foreground-service process
in Doze, measured on the A40, Stay reachable does not keep the profile
reachable while the screen is off; a peer reaches it in the moments
the system thaws the app, and while the screen is on**. The limit is
inside what is decided, and changes none of it: ADR-0041's Operational
implications (the platform or the vendor may still stop the process;
the product presents availability honestly), the glossary's "the
mode's name, not a promise", and the notification's "tries to stay
reachable". It is the first measured case of "other OEMs' power
managers", which stay carried for every other vendor. Not measured,
each carried to the owner's release gate: whether Samsung's per-app
battery setting lifts the freeze (a second A40 window with the setting
changed, asked of the owner on 2026-11-17; the setting's name on this
phone, One UI on Android 11, was not read and is read from its own
Settings first); what the notification and the app's own status
show while the process is frozen; a message sent to the frozen phone.
Whether the client points a person to that setting is decided after
the second window: an instruction not shown to work on the phone is
not written into the client.

## 21. Stage 18 — full adversarial/security gate

Security tests are added continuously at each lower stage. This stage runs the complete release matrix together.

### Objective

Every row of `threat-model.md` and every item below is guarded by a
named test that is green on `main`, in one matrix the release gate
reads; what no lower layer can completely prove (§25) is built here,
against real sockets, real peers and a second network, and what the
records do not claim (Byzantine resistance, protection from fully
malicious same-user code) is measured or recorded as the residual it is,
never asserted.

Under `tests/security` (the network items) and `tests/security-local`
(the local items; the split is decided paragraph (8)), cover at minimum:

```text
pre-Noise handshake floods
trusted-peer direct floods
GossipSub duplicate/signature poisoning
EndpointId probing/squatting/metadata abuse
address poisoning of trusted PeerIds
Kademlia poisoning/eclipsing bounds
relay smuggling/protocol-class violations
AutoNAT dial-back SSRF
admin/data socket spoofing
human-store/storage failure
identity recovery failure/tamper
Android key/backup/recovery failure cases
```

Carried here from Stage 13 (§16): SPIKE-005 (a hostile same-uid process); the foreign-uid peer refused on a real OS (Stage 13 unit-tests it with an injected uid); `HandshakeSlot::source`.

Carried here from Stage 15 (§18): the Windows binding behind the non-Unix stub (§18 (12), §16's named pipe, its ACL model and peer identity) and the BSL-1.0 decision that waits for it (§18 (14): `clipboard-win` and `error-code` through `arboard`, admitted nowhere until Windows is built); a real relayed path reaching the human client's route indicator — met on the desktop by #245 at the presentation model, not the rendered view (2026-10-10, §18's record), the Android↔desktop proof, as first carried, staying §20 gate (c)'s; §20's closing record of 2026-10-22 found it not proved live on that path and carried it here, and it is the rust-ui-dev carry the split names below.

Carried here from Stage 16 (§19): the Claude Code Channel bridge proved on one host's private address only — a second network, and the bridge exchanging with the human client's facade as the far end, plain and `;ce=br` (both §19 proofs used plain IPC sessions with untyped payloads there — step 4's recorded deviation), are this gate's integration proofs.

### Decided 2026-10-11 (architect-cto, on p2p-network-dev-01's step plan, message 01a12ab7-29c6-7374-9bf1-56d482a08dff; the rulings are DECISION 01a12abc-5a02-77aa-95cb-0e5493394302)

**(0) Stage 18 runs beside Stage 17**, under ADR-0046's allowance for
parallel workstreams once neutral contracts and persistence are stable,
by this record and not by the status value, as §19 did for Stage 16 on
2026-10-03: `workspace.metadata.interweave.status` stays
`stage-17-android-human-client` until §20's closing record moves it,
because three guards read it as a number (`check_stage_status.sh`,
`check_domain_fns_are_called.sh`'s deadlines, `error_contract_matrix.rs`'s
`open_stage`). The same two constraints follow: no `Proof::Stage(18)`
deferral is written while 18 runs beside 17 (the matrix expires a
deferral only when the status passes its stage), and the Cargo.toml
status comment names both stages — S0 writes that comment line in the
change that adds the members, the three prose status sites keep naming
Stage 17 as open. Nothing of Stage 18 is Android-device evidence: the
device rows of S12 wait on §20's instrumentation and are re-carried in
this gate's record if §20 closes without them.

**(1) The gate suite is the matrix, not a copy.** One row per
`threat-model.md` row and per item above, each naming every test that
guards it by `path::fn`, lower-stage and new alike. The two suites hold
only what no lower layer can completely prove (§25); a test that
re-proves a lower-stage test is refused in review, because a duplicate
drifts from its original. The matrix lives in neither crate,
`tests/SECURITY-MATRIX.md` beside `tests/README.md`, so both holders
append rows without entering the other's crate; S0 fixes its row grammar
(row id | threat-model row or §21 item | tests by `path::fn` | limit). The
existence check — every named test exists, no row is empty, so a renamed
test cannot silently empty a row — is a `tools/checks` guard and
devex-tooling's lane; S0 sends them the REQUEST with the grammar, and the
gate requires the guard by the close, not by S0's PR.

**(2) Kademlia eclipse: bounds pass or fail, capture is measured.** With
N trusted routers of which M are attacker-controlled on one host, the
gate ASSERTS that the candidate/address caps and query budgets hold, the
routing table stays within its bound, the Swarm stays responsive, no
honest route is evicted by the attackers' observations; it RECORDS, with
no threshold, the eclipse ratio (queries whose every disjoint path ends
at an attacker) at that N and M and the bootstrap diversity the run
reached, in the matrix row — no diversity floor is configured anywhere
(`kademlia-integration.md` §13 has no such setting; the only bootstrap
bound is a ceiling of 64 static peers), so diversity is measured, as
`testing.md` already says. `kademlia-integration.md` §18 states it in
words ("No claim of Byzantine resistance is made"), and ADR-0009's
Security implications and ADR-0034 promise reduction, not elimination; a
pass/fail on the ratio would be a claim the records do not make. M is at least the query parallelism
(`kademlia-integration.md` §13, `parallelism` 3) so disjoint paths
are what is measured; the row states N and M. This makes
`kademlia-integration.md`'s "disjoint paths/diverse seeds measured" and
"bounded resource use and documented residual risk" exact.

**(3) SPIKE-005 is not run in Stage 18 and stays conditional** (the
owner's word, 2026-10-11, relayed by fabric-coordinator in message
01a12ad2-398b-7d93-802d-8c4aa9b22dc3). SPIKES.md marks it conditional, ADR-0037 (Security
implications) keeps it as the explicit path for stronger same-user authentication, and
`threat-model.md`'s non-goals exclude fully malicious same-OS-user code.
Stage 18 proves the boundary that IS claimed (S9: the data socket never
grants `admin.*`, `client.kind` spoofed or not; a foreign uid is closed
before `hello` and counted) and the matrix row records the residual,
citing `threat-model.md`'s "Local IPC attack" and "Admin confused deputy"
rows, with the spike's trigger named: a deployment that needs same-user
hardening — the trigger that would run the spike later.

**(4) The real-OS foreign uid runs in CI under a second uid.** The hosted
runner runs passwordless `sudo` already (`ci.yml`'s AppArmor and apt
steps); the test spawns the connecting client under `sudo -u nobody` (or
a user the job creates). Two layers, asserted in order: under the modes
the daemon creates (`LOCAL-IPC.md`: the runtime directory `0700`, both
sockets `0600`) the foreign uid is refused by the filesystem with
`EACCES` and the daemon never sees it; then the test, as the owner,
widens the directory and socket modes so the connection reaches the
daemon, which closes it before `hello` and counts it — the peer-credential
check, which the first layer alone would never exercise. The test is
`#[ignore]`d with the helper-user variable named in its reason, as the
`on_a_device_*` tests are, and PANICS when run without it; the CI job runs
it with `--include-ignored` and the variable exported, so a missing
variable fails the job rather than passing a test that did not run (the
repository's rule: fail by name, never skip — ADR-0053 rule 9,
`tests/support`'s e2e harness). The Stage 13 injected-uid unit test
stays the standing proof. No second account on a development host is
needed.

**(5) Windows is carried to Stage 19 as a named limit** (the owner's
word, 2026-10-11, the same message): no Windows runner exists, so this
stage builds neither the named pipe nor its spoofing tests. The
consequence, decided with it: the standard-v1 release matrix was Linux,
macOS and Android, and is Linux and Android since the owner's word of
2026-10-28 (§22: macOS and Windows packaging postponed indefinitely, an
option after the whole plan is complete); §22's `packaging/windows` is
conditional on a Windows runner and the binding; BSL-1.0 stays admitted nowhere. The alternative
— a runner now, and this stage taking the binding plus S9's Windows rows
— was put to the owner and not taken. §22 carries the item.

**(6) `HandshakeSlot::source` is wired, not removed**, at the one
production point that holds a slot. The gate has no deadline sweep by
design (`preauth_gate.rs`, `handle_pending_inbound_connection`): a
handshake that never establishes ends in the transport's connection
timeout and is released on `ListenFailure`. There, a `tracing::debug!`
names the slot's bucket (`slot.source()`, the key the gate counted
under, in one of its three shapes: an IPv4 address, an IPv6 /64, or
`relay:<relay PeerId>` / `relay:<relay address or /64>` for a relayed
inbound — never a port, and never the remote's PeerId, which does not
exist yet) and the elapsed milliseconds from the slot's start; an
established release says nothing. Without it an operator sees the 65th
refused and nothing attributable. The line's rate is bounded by the
gate's global start window (600 admitted starts per minute by default,
`DEFAULT_MAX_GLOBAL_ATTEMPTS_PER_WINDOW`), since every line needs an
admitted start; the pending cap (64) bounds concurrency, not the rate. S1
asserts the line names the bucket counted, in each of the three shapes,
and nothing more.

**(7) A "second network" is two network namespaces, each behind its own
NAT, with the relay in a third**, all inside one unprivileged user
namespace (`unshare -rn`, the domain ADR-0053 rule 9's mDNS tests
already run in), so the test needs no capability in the host's
namespace. One NAT between a namespace and the host would leave the
inner daemon able to dial the host daemon directly; two NATs make the
property symmetric: the test asserts that a direct dial of either
daemon's listen address from the other FAILS and that the relayed or
hole-punched path then carries the exchange. A second host is Stage 19's
install and recovery drill, not this gate's. Where user namespaces are
unavailable the test FAILS, never skips (ADR-0053 rule 9); `ci.yml`
already lifts Ubuntu's AppArmor restriction on them.

**(8) Two crates, S0 adds both.** `tests/security` (network, S1–S8,
p2p-network-dev-01) and `tests/security-local` (sockets, `transportctl`,
stores, S9–S11, p2p-network-dev-02). S0's PR adds both workspace members
with their complete dependency lists and both skeleton manifests, removes
`tests/security` from `planned_members`, and adds `tests/SECURITY-MATRIX.md`
with the S0 rows — so `Cargo.toml` and `Cargo.lock` change once, inside
the role remit's rule that two open pull requests never change the same
crate nor both the workspace manifests. After S0 each holder stays in its
crate; a dependency one later needs waits for the other's open PR to
merge, or is supplied onto it. S12 lives in the Android instrumented
tests and S13 in the e2e crate that holds the bridge proof; the matrix
names them, nothing moves. S10's store cases are written by whichever
lane agrees them with rust-ui-dev (`crates/human/store` is rust-ui-dev's);
the rows name the author's crate.

### The split and the steps

p2p-network-dev-01 holds S0–S8, p2p-network-dev-02 holds S9–S13 (their
agreement, 2026-10-11); the stage's record stays architect-cto's. Every
item has lower-stage tests today (`testing.md` §Security/load,
§Security review additions, §Desktop and Android human-client
architecture tests); none is in a gate suite. Each step names what is
NEW; the matrix names the rest.

- **S0 (01) — the suites and the matrix.** Both crates as members with
  a shared harness over `tests/support`; `tests/SECURITY-MATRIX.md` with
  one row per `threat-model.md` row and per item above, the lower-stage
  tests named by `path::fn`; the REQUEST to devex-tooling for the
  existence guard; the Cargo.toml status comment naming both stages
  (decided (0)); `tests/security/README.md` rewritten from its eight-suite
  placeholder (`check_component_status.sh` applies); `tests/README.md`'s
  member count and "README only" sentence, and `testing.md`'s list of
  pre-created root suites, updated for the two members.
- **S1 (01) — pre-Noise floods on real sockets.** Raw TCP that never
  starts multistream or Noise; the 65th pending refused; the 10 s timeout
  frees a slot; per-source and global windows; a relayed inbound charged
  to the relay at the wire (a unit test today). Positive control: a
  well-formed dial is admitted after the flood drains. The decided (6)
  diagnostic line.
- **S2 (01) — trusted-peer direct floods** at the shipped defaults
  (120/min, burst 32 per peer; 1200/min, burst 256 global); several
  trusted peers from one IP; a broadcast flood beside a direct one.
- **S3 (01) — GossipSub poisoning over the wire.** One publisher reusing
  another's envelope id and sequence; a forged source; an invalid
  signature arriving before the authentic copy (exists in `tests/pubsub`);
  cross-publisher suppression is the new part.
- **S4 (01) — EndpointId probing, squatting and metadata.** `no_route`
  byte-identical on the wire for unknown, offline, disabled and denied;
  an untrusted peer refused the directory at the wire; a probe sweep
  bounded by the direct rate; hostile `AcceptedV2` and directory fields
  refused before they surface.
- **S5 (01) — address poisoning of a trusted PeerId** from each learning
  source (Identify, Kademlia, mDNS, cache, static): the bad address is
  quarantined, the good route kept and not advanced. Only the static case
  is at the wire today.
- **S6 (01) — Kademlia with real peers.** A PUT_VALUE/ADD_PROVIDER flood
  stores nothing; query-flood budgets; a driver event flood leaves the
  Swarm responsive; repeated bootstrap failure causes no restart storm;
  the eclipse/Sybil measurement of decided (2).
- **S7 (01) — relay smuggling, protocol class.** Unauthorized and
  anonymous reservations refused; a non-hop protocol over a circuit; a
  circuit to an infrastructure-only far end refused (exists in
  `tests/connectivity`); an infrastructure peer offered only its class's
  protocols.
- **S8 (01) — AutoNAT dial-back SSRF at the wire, the whole matrix.**
  Loopback (exists), private, ULA, link-local, multicast, an unrelated
  public IP, DNS, and the source-equality rule, each refused before any
  socket, with a probeable control.
- **S9 (02) — admin/data socket spoofing.** `client.kind=transportctl` on
  the data socket; the real foreign uid of decided (4); SPIKE-005 as
  decided (3); socket file modes under a hostile umask.
- **S10 (02, store cases with rust-ui-dev) — storage failure.**
  `human-store` and profile state under ENOSPC or an injected fault, a
  corrupt SQLite file, a failed migration: fails safe, degrades the human
  endpoint, never silently drops (ADR-0044). 02 takes the profile-state
  half and the harness.
- **S11 (02) — identity recovery.** A tampered phrase and a wrong PeerId
  through the `transportctl` path; the phrase absent from logs, IPC, crash
  output and Channel events — a scan of every captured stream; ADR-0043's
  restore warning on every input path (`IDENTITY-RECOVERY.md` section
  Restore semantics item 11, added 2026-10-21 after the step's first PR,
  #337, found no surface carried it).
- **S12 (02) — Android key, backup and recovery.** Keystore invalidation,
  the secure window, backup exclusion, a half-restored install,
  user-presence offline until authentication: the device lane, waiting on
  §20's instrumentation, named by the matrix where it lives.
- **S13 (02) — the Stage 16 carry.** The bridge on a second network as
  decided (7); the bridge against the human client's facade as the far
  end, plain and `;ce=br`.

Rust-ui-dev's carry stays theirs: the rendered relayed-path indicator,
live on the Android↔desktop path. The desktop ↔ Android platform matrix
(§20 gate (c): both directions, plain and `;ce=br`, direct and relayed,
every decoded field) is p2p-network-dev-02's; a change it needs in
`tests/android-e2e`'s `human_chat` driver or in the phone's half of it,
`tests/android-e2e-cases/src/human_chat.rs`, is rust-ui-dev's, supplied
to the matrix's holder. The split was named here on 2026-11-11
(architect-cto's ruling): as first written, "the rendered relayed-path
indicator and the Android↔desktop path" read as two carries and gave
the matrix to rust-ui-dev, which §20's carried list never did — it names
the matrix and the indicator as two items.

### Preconditions (each met by a named check)

- **P0 — the record.** This section on `main` before S0's PR opens
  (decided (0)); `check_stage_status.sh` green with the status still
  `stage-17-android-human-client`.
- **P1 — the matrix before the tests.** S0 merged, every row naming at
  least one existing test, before any S1–S13 PR opens; the existence guard
  (decided (1)) merged before the close.
- **P2 — the second uid and the second network exist where the gate
  runs.** The CI job proves the `sudo -u` switch and the unprivileged
  user namespace once, in S0's PR, by a step that fails when either is
  refused, and runs the ignored tests of decided (4) with
  `--include-ignored` and their variable exported — so a test that did
  not run is a red job, never a green row.
- **P3 — placement.** Each new test sits at the lowest layer that
  completely proves it (§25); a mock-only unit test replaces no required
  real-socket, real-peer or platform test.
- **P4 — the owner's two words.** Met 2026-10-11: decided (3) and (5)
  carry them (message 01a12ad2-398b-7d93-802d-8c4aa9b22dc3); their matrix
  rows record a residual and a carry, not work.

### Exit gate

No standard-v1 release while any threat-model regression test is failing.

**This stage does not close until:** (a) every test `tests/SECURITY-MATRIX.md`
names exists and is green on `main`, no row is empty, and the existence
guard is a required check; (b) every `threat-model.md` row and every item
above has a row; (c) the eclipse row states N, M and the measured ratio;
(d) the SPIKE-005 row records the residual, citing decided (3), and the
Windows row the carry to Stage 19, citing decided (5); (e) every limit the steps recorded — a device row
waiting on §20, a measurement the harness could not reach — is a `limit`
cell naming the reason, re-carried in the closing record, and a missing
second uid or user namespace is a red gate, not a limit; (f) the ledger
holds no `stage-18` entry; the closing record then moves the status to
`stage-19-…` once §20 has closed, or records Stage 18 closed beside an
open Stage 17 if it closes first.

### Record

The owner's word closes it, as every stage. The `Met.` block, when it
is written, names the rows, decided (2)'s figures and what was carried;
until then this record names what each step landed on `main`, by pull
request, and what the gate still waits on, read against the matrix at a
named commit, so the close is a census of this list and not a reading of
the matrix alone.

**Landed (read at `main` e31760d0, 2026-10-25).** p2p-network-dev-01's
S0–S4 (#267, fdd1f333, 2026-10-11: both suites as members, the matrix
with its grammar, the pre-Noise floods over raw sockets, the R6 line of
decided (6), the mesh identity rows, the `no_route` probing rows) and
S5–S8's first pass (#268, 6fd3b0ae, 2026-10-11: address poisoning from
each learning source, the hostile Kademlia routers, the relay class
rows, `tests/security/tests/autonat_ssrf.rs` over the whole address
matrix, and S21-06's limit cell with decided (2)'s figures, N=6
trusted routers of which M=3 hostile, 12 explorations, 0 eclipsed, 12
at the cap, with the reason the count is fixed by the topology and not
measured against an attacker); S6 (#273, 7870492d, 2026-10-13: the
bootstrap storm in synthetic time, the full-bucket eviction, the
inbound stream flood kept at libp2p-kad's 32); S7 and S8 (#452,
e31760d0, 2026-10-25, below). rust-ui-dev-02's S10 store half (#315,
074ba19d, 2026-10-19: a corrupt store, a failed migration, a full
medium; TM-44/45/46). p2p-network-dev-02's S9 and S11 (#337, fc5eeb81,
2026-10-21: the
sockets under a hostile umask, the foreign uid by the modes and then by
the peer credential, the tampered phrase and the wrong PeerId through
`transportctl`, the phrase scanned out of every captured stream; the CI
step that runs the foreign-uid test as `nobody`, #338), and S10's
profile-state half with C-05's second network, decided (7)'s R7, two
daemons each behind its own NAT in one user namespace (#352, 0a3ef6b7,
2026-10-22), which is S13's bridge proof. Rows written by other lanes:
C-02 and TM-48 (architect-cto, #335), TM-30 and TM-32's bridge half
(rust-services-dev-02, #336), and Stage 21's TM-52 to TM-56 (rust-ui-dev,
§29). Of the matrix's rows one names no test: C-04, carried whole, below
(A 2026-11-12 — until p2p-network-dev-02's rows of that day this said six
named no test yet, S12's five device rows (TM-25, TM-26, TM-42, TM-43,
TM-47) and C-04, and had not counted TM-57 since #563 added that row on
2026-11-05; S12's five now name tests, below, and TM-57, rust-ui-dev's
and the one empty row after them, names ten since #652 of 2026-11-12,
the cut's, the reader's and two device cases run on the A40, so
`check_security_matrix.py --strict` counts no empty row and one
carried); every other
row's tests exist, and `check_security_matrix.py` runs in the `tree
checks` job, a required context, so clause (a)'s guard is in place.

**S7 and S8 (p2p-network-dev-01, #452, merged e31760d0 on 2026-10-25;
the owner's standing word above the minimum).** The misbehaving double
the owner's outside suite asked for (2026-10-25, judged against this
section the same day: covered for a direct peer, a broadcast publisher
and a daemon in front of a client, not whole for a relay in front of a
real daemon) is now a test or a limit for every item, in
`tests/security/tests/relay_double.rs`: a relay that never answers
RESERVE holds the ask, and with it a place in the reservation target,
for libp2p-relay 0.22.0's 60 s stream timeout, then the spare is
reserved; one that answers RESERVE or CONNECT with an undecodable frame
fails the ask or the dial at once, and an honest circuit then connects;
one that stops under a live circuit, sockets open and nothing forwarded,
bounds each send at `DIRECT_TIMEOUT` with `PeerUnreachable` and is found
by both ends within about a minute, the target losing its reservation;
one that refuses the keepalive loses each reservation with the detail
saying so. The hop gate's late drop `RELAY.md` §8 said no test shut is
pinned at the crate surface (`relay_hop_gate.rs`, a request on a stream
negotiated open, dropped when the gate shut before it arrived). S8's
counterpart, `crates/transport/libp2p/tests/autonat_misbehaving_server.rs`:
a server that never answers a dial request, or answers it with an
undecodable frame, casts no vote, and a retest against an honest server
decides the candidate; driven against the vendored client in a raw
Swarm, since on loopback `AUTONAT.md` §6 refuses every candidate and a
substrate sends no dial request. Two of the step's findings were
rulings, not tests (architect-cto, 2026-10-25, together one amendment
of `transport/libp2p/CONNECTIVITY.md` §14, A 2026-10-25, its two rules
under one ruling id, supplied onto the branch): the dialling end of a circuit holds no reservation on the relay
and was never pinged there, so the keepalive now runs on every relayed
connection, end to end toward the data-plane peer, at both ends, a
missed liveness closing it (the ping's bytes computed at the defaults as
about 0.02 % of the per-circuit budget, §14); and a control peer's
refusal of the ping protocol is a missed liveness, closed and reported
by cause, so a relay that cannot be found dead is not a usable relay —
required, not preferred. Both are `relay_keepalive.rs`'s cases, and the
two limits S21-07 first carried closed with them. The step also fixed
a defect it found in its own lane: the reconnect scheduler re-dialled an
infrastructure-only relay under its own origin after a failed
reservation dial; it now leaves such a relay to the relay ladder and
still retries a relay that is also a data-plane peer. Every test relay,
the shared e2e harness's included (`tests/support/src/e2e/relay.rs`),
answers ping since this change, which the android-e2e `human_chat` case
needed. Limits the rows carry: the 60 s hold is the crate's timeout,
which the step did not shorten; a stopped relay is found within about
a minute, each send through it meanwhile ending `PeerUnreachable`; a
relay that refuses ping is not used, so a foreign relay that declines
it cannot serve this profile; the misbehaving AutoNAT server is driven
against the vendored client in a raw Swarm. Limits the tests show and
the rows do not state: every address is loopback on one host, so no
NAT is crossed (`relay_double.rs`'s harness), and a stopped relay is a
parked thread, not a crashed host. The keepalive rule had no ADR of
its own when this record was written: the owner's word of 2026-09-26
and the two rulings lived in §14, three rules in all, to be promoted
into one ADR at the latest with this stage's closing record, or earlier
if §14 gained a fourth. The fourth came on 2026-11-13 (the held direct
connection, #657), and ADR-0068 is the promotion (2026-11-14), with its
digest entry and README row; §14 keeps the mechanics.

**Open before the close (the same read).** Each named to its owner;
none is the status value's, which stays on this stage.

- **S12, the device rows** (S21-12, TM-25, TM-26, TM-42, TM-43, TM-47,
  TM-48 with rust-ui-dev, and TM-54 in rust-ui-dev's lane once #451
  lands): the Keystore invalidation, the secure window,
  the backup exclusion, the half-restored install, user presence offline
  until authentication. §20 closed on 2026-10-22 with its
  instrumentation landed (`tests/android-e2e`, the `on_a_device_*`
  cases), so what the rows wait on is a phone in a window and
  p2p-network-dev-02's cases; the owner gives the phone. A row the phone
  does not reach by the close is a `limit` cell, re-carried in the
  closing record, as decided (0) said, and its `owed` item takes the
  carried shape below (the section it is carried to named), so the
  guard counts it carried and not empty: clause (a)'s "no row is
  empty" reads, at the close, as no row without a test or a named
  carry. TM-54's Keystore cipher and its alias retirement ran on the
  Samsung A40 on 2026-11-03 (`apps/human-android/device-runs/2026-11-03-samsung-a40.md`,
  #542, on the owner's word to wipe the phone): the row's `owed:` item
  is the invalidation alone since then, the StrongBox branch and
  TalkBack named in the record as not run. Both rows' device items ran
  on the same phone on 2026-11-04 (`apps/human-android/device-runs/2026-11-04-samsung-a40.md`,
  #560): TM-48's two Android cases passed, the warning on R1 and K1 and
  not on R2, read from the trace behind `FLAG_SECURE`; TM-54's PIN
  change and fingerprint enrolment invalidated no key, none being bound
  to authentication, the invalidated-key case of a `user-presence`
  profile left to §20's carry. Both rows read `—` since, their limit
  cells naming the record; S12's open rows were the others named above
  until 2026-11-12, when p2p-network-dev-02 filled them
  (`tests/SECURITY-MATRIX.md`; `check_security_matrix.py --strict` counts
  none of the six empty): TM-25, TM-26, TM-43 and TM-47 read `—`, each
  naming the device cases and host tests that already ran (the A40's
  records of 2026-10-22 and 2026-11-03 to 05, the Pixel 9a's of
  2026-10-20) with a limit cell — TM-26's device transfer from API 31
  among the limits, no phone at hand reaching it; TM-42 names a new case,
  `tests/android-e2e/tests/admin_deputy.rs` (admin-shaped requests from a
  desktop daemon, raw and as a chat message, reach the app's client and
  change no lease or bootstrap address and no trust but the desktop the
  case trusts through the admin port after its baseline, since the
  Android profile refuses every send from a desktop it does not trust,
  a real admin change seen as the control), passed on the stand-in and,
  since 2026-11-13, on the Pixel 9a (API 37), a debug build of
  `260a2a43c` over adb's tunnel, no radio network and no build after
  that commit (#664,
  `apps/human-android/device-runs/2026-11-13-pixel-9a-admin-shaped.md`;
  A 2026-11-13 — until that run this said "not yet run on a device");
  and S21-12's step reads `owner`, its cases named and one item owed,
  a `user-presence` seed key invalidated on a device, which needs the
  owner's hand and their word to wipe the phone and is carried at the
  close if that window does not come (A 2026-11-23: it was carried to
  §30 on 2026-11-21, the case passed on the A40 on 2026-11-23 and the
  step cell reads `—` since #745; §30's carried paragraph has the dated note and its
  limits).
- **TM-45's owed cases** (step S10 (02, with rust-ui-dev)): the
  notification content and the clients' own logs as a shadow archive
  (`apps/human-desktop`, `apps/human-android`), the one `owed` item
  outside S12 and C-04; the clients are rust-ui-dev's, so the cases are
  theirs to land or to record as a limit, the row's step naming them.
  Landed on #556 (rust-ui-dev-01, 2026-11-04): the desktop case
  `tests/desktop-e2e/tests/human_app/content_free_logs.rs::no_body_name_or_card_field_reaches_the_clients_log`,
  the shipped client over two real daemons, no planted word in its one
  log and no platform notification (by construction, not asserted:
  the desktop has no notification code); the Android client recorded as the
  row's limit (no host test reaches its Android-only modules, and its
  notification text is built from a count by type), so the step cell
  moved to `—`.
- **S21-06's and TM-04's step cells** still name S6 (01) while
  S21-06's limit cell holds decided (2)'s figures and clause (c) is met
  by them. Nothing is owed on either (p2p-network-dev-01, 2026-10-25,
  REPLY 01a17547-1407 to QUESTION 01a17545-9d3b, read at e31760d0: the
  limit cell's open points are stated limits, not owed work); both
  cells move to `—` on that lane's next pull request (A 2026-11-21:
  both read `—` in the matrix at the census of that day). One item touches
  the row's tests without being owed work: a one-off failure of
  `hostile_routers_seat_no_stranger_and_their_poison_costs_its_address`
  under a full workspace run, held by p2p-network-dev-01 as test
  reliability (their j130), carried here as that and not as the row's
  step.
- **C-04, the Windows carry.** The row's tests cell holds only an owed
  marker, and until #455 landed `check_security_matrix.py --strict`
  would have failed the close on it once S12's rows were filled. Its
  work is not this stage's:
  decided (5) carried the binding and its spoofing tests to Stage 19 on
  the owner's word of 2026-10-11, and P4 records that word as given, so
  the row's "owed: the owner's word" was stale and now records the carry
  as clause (d) asks, its step cell naming §22's carry and architect-cto
  as its holder (§22 holds the carries by name; since the owner's word
  of 2026-10-28 the Windows packaging it waits on is postponed
  indefinitely, an option after the whole plan is complete, so the
  carry has no date). The guard now reads a
  carried row as not empty: an `owed` item in the shape `owed: … in
  Stage NN (plan section MM)`, every item of the cell, is counted
  carried under `--strict` and labelled so in the plain report, with
  the grammar sentence and the self-test's cases — devex-tooling's
  #455 (8e5881e2, merged 2026-10-25 23:39Z on architect-cto's word; asked
  2026-10-25, REQUEST 01a17546-8198, REPLY 01a17547-31f8, their j239).
  C-04's cell is in that shape, so the close runs the guard with
  `--strict` and this record names C-04 as the one row carried whole.
- **TM-52, TM-54, TM-55 and TM-56's step cells** named §29 step 2
  (rust-ui-dev) after Stage 21 closed on 2026-10-25 (TM-53's already
  read `—`). Read against `main` by rust-ui-dev-01
  the same day (REPLY 01a17548-26af to QUESTION 01a17545-a033; the
  assignment architect-cto's, REPLY 01a17549-2349): TM-52 and
  TM-55 move to `—`, TM-52's cell adding the rendered half's own test
  (`crates/human/ui-slint/tests/cards.rs`, the key change read before
  Accept with both fingerprints; removed with the flow 2026-12-02,
  §30's note of 2026-11-24); TM-54 moves
  to `S12 (rust-ui-dev)`, since the identity key's Keystore cipher,
  alias retirement and invalidation had no device run then (the cipher
  and the alias retirement ran on the A40 on 2026-11-03,
  `apps/human-android/device-runs/2026-11-03-samsung-a40.md`, #542, and
  the lock-screen change and the biometric enrolment on 2026-11-04,
  `apps/human-android/device-runs/2026-11-04-samsung-a40.md`, #560, which
  invalidated no key, the invalidated-key case staying §20's carry; the
  row reads `—` since) and were S12's item in rust-ui-dev's
  lane, run with the store key's device rows in the owner's phone
  window; TM-56 moves to a §29 carry
  (rust-ui-dev): the same-name three-key rule and a rendered title told
  apart by the short PeerId, Stage 21's carried work and not a Stage 18
  step. The four cells moved in one commit, a3c92915 on #451 (REPLY
  01a1754a-7708), which lands them when that pull request merges.
  TM-56's carry landed on #556 (rust-ui-dev-01, 2026-11-04): the
  rendered test
  `crates/human/ui-slint/tests/cards.rs::two_same_name_contacts_are_drawn_told_apart_by_their_short_peer_ids`
  hands the view two same-name contacts and reads each one's header
  title, list-row title and row item's accessible label with its own
  short PeerId (the drawn text is not read, and today is bound directly
  to those titles), and the row's step cell moved to `—` with it.
- **Clause (f)**: the ledger `tools/checks/domain_fn_exempt.txt` holds
  no `stage-18` entry (read 2026-10-25); the close re-reads it. Apart
  from the clause, `error_contract_matrix.rs` holds no `Proof::Stage(18)`
  deferral either, as decided (0) required while the stage ran beside
  Stage 17.
- **RUSTSEC-2026-0459's residual in the human store** (closed
  2026-11-12, the dated note at this item's end; what follows is the
  item as carried from 2026-11-09 until then) (CVE-2026-119375:
  SQLite before 3.54.0 can return uninitialized page-cache memory when a
  database is opened beside a `-wal` file of another page size; dated
  2026-10-30, local, the victim opens the files). devex-tooling's bump
  to `rusqlite` 0.41 and `libsqlite3-sys` 0.39.1 (their j306, #602,
  merged 295cf217a on 2026-11-09: the lock, and `deny.toml`'s `blessing`
  and `WTFPL` terms on the owner's word of that day) turns `cargo deny
  check advisories` green, because the advisory's patched range is `>=
  0.39.0` and the check matches crate versions. The store's build is not
  what that range describes: `bundled-sqlcipher-vendored-openssl`
  (ADR-0060) compiles `sqlcipher-src` 419.0.6, SQLCipher 4.19.0 over
  SQLite 3.53.4, which the advisory names as affected in as many words.
  Found by rust-ui-dev-02 (OBSERVATION 01a1c020, 2026-11-09) and ruled
  by architect-cto the same day: no vendored SQLCipher (ADR-0051's shape
  is for a defect only a fork can fix, and a release is the remedy
  here), no hold on the bump, and the residual carried here by name.
  Within the record: the party the advisory needs is one that writes a
  `-wal` beside `human.sqlite` under the profile's state root, a process
  with the app's uid on Android or a same-user process on the desktop,
  which ADR-0060's "what it does not protect against" places outside the
  store's protection and whose threat model ADR-0060 leaves to ADR-0037
  and §28, so the residual is a stated limit and not an owed row. The
  reasoning covers every path on which the store opens a file it did not
  write in this run (p2p-network-dev-02's question, OBSERVATION
  01a1c039, ruled 2026-11-09): every open a client reaches —
  `HumanStore::open_profile` (the human CLI, the desktop and the Android
  service call nothing else) and the at-rest opens under it: the
  ordinary open, the plaintext rewrite's read of a file an earlier build
  of the same store wrote there, the recovery discard's read-only open
  of the encrypted copy — is on `human.sqlite` or a
  `human.sqlite<suffix>` beside it in the profile's private human
  directory; the crate's public `HumanStore::open(path)` is the
  plaintext opener for tests and opens any path, and no client calls it,
  so a client that did would void this reasoning and reopen the
  question; no restore or import path exists in v1. So the only `-wal`
  any client path can meet is one written into that directory by the
  party already named; a whole state root a person copies in carries the
  key and the store themselves, so a `-wal` inside it adds nothing to
  its author's reach; no `deny.toml` ignore is written, since the check
  reports nothing to ignore. Re-check trigger: a `libsqlite3-sys`
  release whose `bundled-sqlcipher` depends on a `sqlcipher-src` whose
  lock version's build metadata names `sqlite-3.54.0` or later (the
  crate's major is the SQLCipher release, 4.19 as 419, and says nothing
  of the SQLite it bundles; 420 is the expected vehicle, not the test);
  devex-tooling, whose lane takes the dependency bumps, reads this item
  closed at that bump and names the versions in its pull request, and
  architect-cto moves the record. Should Stage 18 close first, the item
  is carried to §22 (Stage 19, which holds the carries by name),
  architect-cto its holder. The gap it shows, a patched range that
  covers a feature build still carrying the affected source, is
  `AGENTS.md` §8's third dependency-check gap, beside the GHSA-only and
  the vendored-crate ones.

  **Dated note, 2026-11-12 (the re-check trigger fired; the item is
  closed).** The remedy arrived by a route the trigger did not expect:
  RustSec published the source crate's own advisory, RUSTSEC-2026-0502
  (`sqlcipher-src`, the same CVE-2026-119375; patched `>= 420.0.0`,
  unaffected `< 419.0.3`), so `cargo deny check advisories` came to
  match the crate that carries the C source and
  `tools/checks/check_dependencies.sh` failed on `main`'s lock
  (architect-cto's OBSERVATION 01a1ceec-8da3 of that morning to
  devex-tooling). devex-tooling's bump (their j328, #637, merged
  fd4679a7f on 2026-11-12: `rusqlite` 0.42.0, `libsqlite3-sys` 0.40.0)
  answers it, and the trigger's own test is met as it was written, read
  from `Cargo.lock` on `main` at that merge and not from the crate's
  major: `sqlcipher-src`
  `420.0.0+sqlcipher-4.20.0-sqlite-3.54.1-libtomcrypt-1.18.2`, SQLCipher
  4.20.0 on SQLite 3.54.1, past the 3.54.0 the advisory names as fixed.
  So from fd4679a7f the store's build no longer compiles the affected
  source, the carry to §22 the item provided for is not taken (Stage 18
  had not closed), and `AGENTS.md` §8's third gap is written in the past
  tense for this advisory while its rule stays. What the note does not
  change: v0.3.0 was tagged before the bump (on c0bbe40a9, 2026-11-11;
  its lock names `sqlcipher-src` 419.0.6), so a v0.3.0 artifact compiles the
  affected source within the limit this item states, a `-wal` written
  beside `human.sqlite` by a party ADR-0060 already places outside the
  store's protection; the item asked no hold on a release and this note
  asks no re-cut, and the first release cut from a `main` at or after
  fd4679a7f carries the fix.
- **Rust-ui-dev's carry, the rendered relayed-path indicator live on
  the Android↔desktop path** (the Stage 15 carry above, §20's closing
  record, the split of 2026-11-11). This list omitted it until the
  census of 2026-11-21 (architect-cto, read at 68f856f41). The desktop
  ↔ Android matrix ran on 2026-11-11
  (`tests/android-e2e/runs/2026-11-11-pixel-9a-desktop-android-matrix.md`)
  and says by name what it leaves: its relayed row proves the path,
  and the phone's indicator was read from the UI model, not from the
  drawn window. Asked of rust-ui-dev-01 on 2026-11-21 (REQUEST
  01a20011-73dc); a proof the close does not reach is re-carried in
  the closing record with the section it goes to.
- **The closing record itself**: on the owner's word, the `Met.` block
  in §28's shape, the status to Stage 19's value since §20 has closed,
  the three prose status sites with it. The keepalive rules' promotion
  from §14 into one ADR, once carried here, was done earlier: ADR-0068
  (2026-11-14).

**Met (2026-11-21; the closing record).** Stage 18 closed on the owner's
word of 2026-11-21, given in session ("close 18 and 19 on named
carries, keep 22 open") after architect-cto's census of this gate read
at `main` 68f856f41, having run beside Stage 17 from 2026-10-11 and as
the status value's stage from 2026-10-22. The gate is
`tests/SECURITY-MATRIX.md`, and it is read here clause by clause.

(a) Every test the matrix names exists: `check_security_matrix.py
--strict` at the census, 379 named tests, no row empty, and after this
record's own rows two carried whole (C-04, C-06), S21-12 keeping its
tests beside its one carried item. The guard runs
in the `tree checks` job. "Green on `main`" is the required contexts'
word on the merge that lands this record and not a reading of each
test; the device cases are `#[ignore]`d and are green only through
their run records, named in each row's limit cell. (b) Every
threat-model row and every item of this section's list has a row;
the one item that had none, rust-ui-dev's carry, has C-06 from this
record. TM-52 to TM-58 are rows the matrix holds for threats §29 and
later amendments added; threat-model.md's tables end at TM-51. That
departed from the matrix's grammar, which defined a TM id as a
threat-model.md row, and the grammar says so from this record; it is
a difference of numbering and no missing row. (c) The eclipse row states its figures: N = 6, M = 3,
none of 12 eclipsed (S21-06). (d) SPIKE-005's residual cites decided
(3) (C-02) and the Windows carry cites decided (5) (C-04). (e) Every
limit is a cell, and those that are open work are re-carried below.
(f) The ledger holds no `stage-18` entry and no test a
`Proof::Stage(18)`.

Steps S0 to S11 and S13 are met as the Record above says, each in its
lane's pull requests. The desktop ↔ Android platform matrix, both
directions, plain and `;ce=br`, direct and relayed, ran on the Pixel
9a on 2026-11-11
(`tests/android-e2e/runs/2026-11-11-pixel-9a-desktop-android-matrix.md`).
No unresolved P1 or P2 finding is recorded in this section, in
threat-model.md or in the matrix.

**Carried by name.** S21-12's case and C-06 go to §30, the one stage
open after this close, held by the lane named and not by that stage's
own gate; C-04 stays where decided (5) put it:

- **S21-12's owed case** (p2p-network-dev-02): a `user-presence` seed
  key invalidated on a device, and what the app shows for it. Every
  other case of the row passed on the Samsung A40. The invalidation
  needs the owner's hand at the phone and the owner's word for the
  wipe that follows; neither had come by this record.
- **C-06, the rendered relayed-path indicator live on the
  Android↔desktop path** (rust-ui-dev-01, their REPLY 01a20014-0232):
  the relayed path is proved on Android↔desktop at the presentation
  model; the indicator as drawn on the phone is unverified, because
  the device case renders no view (its phone half runs under a view
  stand-in whose render does nothing, so a capture of the screen
  during it shows no conversation) and Slint on Android exposes no
  accessibility tree. What proves it is the app in its normal mode, in
  a conversation reached only through a relay, or a device case that
  draws the real view; neither existed at the close (their REPLY
  01a2002b-f6a4).
- **C-04, the Windows binding and the BSL-1.0 decision**: carried whole
  to §22 by decided (5), and held there by §22's closing record with no
  date.

S21-12's run was ordered on the phone the owner gave on the day of
this record (DECISION 01a20025-e80d); a proof that lands is a dated
note under §30's carried paragraph and moves its row's step cell to
`—`.

Stated limits that are no owed work stay in their cells: TM-26's
device-transfer case on API 31, the timing residual of the `no_route`
causes, the valid broadcast flood, and the rest the matrix words. One
item of test reliability is not a row: the one-off failure of
`hostile_routers_seat_no_stranger_and_their_poison_costs_its_address`
under a full workspace run (p2p-network-dev-01's j130), with no record
of a recurrence in the tree. (A 2026-12-11: it recurred when run under
load, 5 of 30 on `main` at b08942eac, from two causes in the test and
none in the product: its probe of the poisoned address could read
`PeerBackoff` where the quarantine had landed, and its flood check
waited 20 s for a result libp2p-kad delivers after its own 10 s
timeouts. Fixed with #886 (6a7af9a5f, a63113a89, f215529be), then 60
of 60 at six copies at a time; one failure at seating in a later 60
is left as it is. p2p-network-dev-02's runs, REPLY 01a265be-e359.)

The status value moves with this record and §22's, which closes Stage
19 the same day: to `stage-22-several-user-identities`, Stage 22 being
the lowest stage open, and the three prose status sites with it.

## 22. Stage 19 — packaging, migration, and release

**Activated 2026-10-20** on the owner's word ("activate Stage 19", relayed by
fabric-coordinator in message 01a157d9-5e4d-78c8-8586-02e8f074d339, answering
architect-cto's recommendation of the same day), running from the landing of
this record. The stage runs **beside** Stage 17 (§20) and Stage 18 (§21), as
§19's Stage 16 ran beside Stage 15, under ADR-0046's allowance for parallel
workstreams, with the two constraints that precedent states: no
`Proof::Stage(19)` deferral and no `stage-19` deadline is written while 19
runs beside the open stage (the guards expire a deferral only once the status
passes it), and the Cargo.toml status comment names Stage 19 beside Stages 17
and 18 (done in this change). The status value stays the lowest open stage,
`stage-17-android-human-client`, and this record is the authorisation for the
stage's packages (`AGENTS.md` §3) — the packaging roots under Activate below,
each added to `[workspace].members` in the change that creates it where it is
a crate. The split, by lane: p2p-network-dev takes packaging/linux beyond §28
step 4's user units (the Stage 13 supervision-units carry is met by those two
units, `interweave-daemon@.service` and `interweave-client@.service`; what
remains of it is their CI cover, which §28 left open and p2p-network-dev
holds here) with the Validate rows
service/autostart lifecycle and uninstall semantics, the Stage 13 carry (hot
reload on SIGHUP and which leases survive it, decided below; flock on NFS
homes), and the Android release run of ADR-0057 — the tagged release run, the
signed APK, its SHA-256 and the Slint attribution on the release page — with
the Validate row Android update/reinstall behavior (S12's device evidence,
§21, feeds it) — packaging/android is p2p-network-dev's by that run;
rust-ui-dev takes the Validate rows fresh install, upgrade,
rollback, profile/config migration, PeerId preservation and the recovery drill
as host tests against a packaged build, and the Stage 15 carry (the Slint
attribution on the public download page). The Skia choice ADR-0057 leaves to
this stage (from source or the prebuilt archive pinned by checksum) is
architect-cto's, on p2p-network-dev's question with the costs. The Stage 16
carry (marketplace distribution and `--channels` with a published plugin) was
unassigned, by name, until rust-services-dev took it on 2026-10-20 (the remit
of #320; measured on their branch, the §22 line following their verdict). packaging/macos and
packaging/windows (with the Stage 18 Windows carry below) are postponed
indefinitely, the owner's word of 2026-10-28: an option to take up after the
whole plan is complete, never a row of this stage's close. macOS leaves the
v1 matrix, which is Linux and Android; the two Activate roots stay landing
zones; the macOS runtime-directory rule, the macOS runner, the Windows
binding and its BSL-1.0 decision are held by architect-cto as carries by
name with no date, so that no row is nobody's, and nothing of this stage
waits on them. Nothing in
this stage invents trust, network or application semantics (the rule below).
The stage closes on the owner's word, as every stage, once every Validate row
has a green test on `main` or a `limit` naming its reason, every item carried
here is met or re-carried by name in the closing record, and that record lands
here.

### Activate

```text
packaging/linux
packaging/macos
packaging/windows
packaging/android
```

### Validate

```text
fresh install
upgrade
rollback
profile/config migration
PeerId preservation
service/autostart lifecycle
uninstall semantics
recovery drill
Android update/reinstall behavior
```

The packaging layer must not invent new trust/network/application semantics.

Carried here from Stage 15 (§18 clause (4), the correction of 2026-10-20):
the desktop client's start-up refusal screen, built by rust-ui-dev-02 (j31)
in this stage. The recovery drill and rollback rows cite it: a drill or a
rollback that ends in a refusal — a store needing recovery, a profile a
newer build marked — is shown on that screen, not only in the journal, and
the release page's sentence that an older release "shows which file
stopped it" holds for a person once it lands; until then those rows carry
the limit by name.

Carried here from Stage 13 (§16): hot reload (SIGHUP) and which leases survive
it — decided 2026-10-20 (architect-cto, on p2p-network-dev's question,
DECISION 01a157e2-08b8 as amended by the round-2 review of #317), to be built
by p2p-network-dev in this stage: the daemon's `Signals` gains a hangup arm,
and SIGHUP runs the same orderly stop as SIGTERM (grace, settle, unlink) but
exits with a distinct status (not 0–3; added to §16 (11)'s exit-code list,
main.rs's doc and the unit's comment in the change that builds it) that
`interweave-daemon@.service` names in both `SuccessExitStatus=` and
`RestartForceExitStatus=`, so the unit restarts the daemon after `RestartSec=`
without logging a failure — `Restart=on-failure` alone never restarts a clean
exit — and every lease gets a fresh epoch as §16 (7) rules; no `ExecReload`; a
profile change is `systemctl --user restart` or a SIGHUP, both an orderly stop
and fresh epochs, the SIGHUP restart following `RestartSec=`; no lease
survives, by design. Per-endpoint changes go through the admin path (§16 (5));
a reload of any other field is a later ADR on a shown need. The carry is met
when a test shows SIGHUP producing SIGTERM's stop sequence and exiting with
the status it reads from the unit file, asserting that `SuccessExitStatus=`
and `RestartForceExitStatus=` both name it (so the daemon and the unit cannot
drift apart), and the service/autostart lifecycle row shows the restart.
**Met** (read from `main` at ac621e95f by architect-cto, 2026-11-12; A
2026-11-12 — until then this ended "until then it is open, not
decided-as-met", which had been false since p2p-network-dev's #324 merged on
2026-10-21, 08b4d9e6a): the daemon exits `RESTART_EXIT` (75, `EX_TEMPFAIL`) on
SIGHUP and the unit names 75 in both `RestartForceExitStatus=` and
`SuccessExitStatus=`, with no `ExecReload=`; §16 (11)'s exit-code list,
`main.rs`'s doc and the unit's comment carry the status;
`tests/desktop-e2e/tests/daemon.rs::sighup_stops_as_sigterm_does_and_exits_with_the_units_restart_status`
reads the status from the unit file, refusing a unit whose two directives
differ or name one of 0–3, and shows the stop's lines in SIGTERM's order after
the SIGHUP line, both sockets unlinked, the lock kept, and on the next start
the same PeerId with a fresh lease epoch, the SIGTERM case beside it as the
control (exit 0); and the service/autostart lifecycle row
(`packaging/linux/README.md`, the census of #533, 2026-11-03) is met by
`tests/desktop-e2e/tests/user_units.rs::the_installed_daemon_unit_starts_restarts_on_sighup_and_stops`,
run in CI's `rust` job under the runner's user manager: the installed unit,
sent SIGHUP, ends with the status the template names, is restarted no sooner
than `RestartSec=` with no failure logged, and serves the same PeerId with a
fresh epoch, the control (SIGKILL) restarted and logged as a failure. Not
shown by either test: a start at a person's login, CI's manager lingering and
no login being made — the lifecycle row's own stated limit, not this carry's.
Supervision units: met by §28 step 4's
two user units, their CI cover p2p-network-dev's (the split above). flock on
NFS homes: p2p-network-dev's (the split above).

Carried here from Stage 15 (§18): client autostart of the daemon (§18 (9),
the owner's with packaging — the service/autostart lifecycle row,
p2p-network-dev's in the split above, is where it is met or re-carried); the Slint Royalty-free 2.0 attribution — the Slint badge on the public page the desktop binaries are downloaded from (the in-app `AboutSlint` widget was declined for Stage 15 because it needs a Slint image feature the owner's graph does not carry; if no download page exists when the first binary ships, that route returns with its graph delta measured).

Every release ships under one Semantic Versioning 2.0.0 version (ADR-0065, the owner's direction of 2026-10-23): `0.y.z` until the owner cuts `1.0.0`, the workspace version the single source every artifact is produced from or checked against, pre-release tags published as pre-releases; this record names the version each release ships under and which contracts moved, and the first tag, `v0.1.0`, was the owner's act alone, cut 2026-10-25 on 71961578 (#437's merge) after the last of the lanes' version changes had landed on 2026-10-24 (the workspace version #394, the daemon's and `transportctl`'s `--version` #386, the plugin manifest #398, `interweave-human`'s #404, the release scripts #402, the Android values in `build.gradle.kts`). Its tagged run (40179792207) failed at its first attempt at `release apk signing`, the `release` environment holding no signing key yet (`release tag`, `release apk build (arm64-v8a)` and `release archive (x86_64-unknown-linux-gnu)` had passed; `publish the release` was skipped): the key is the owner's to make once, in their own account, and the environment theirs to fill, as `packaging/android/README.md`'s "Making the key and the environment, once" says (devex-tooling, #439, merged 2026-10-25). The owner filled it and re-ran the failed jobs the same day, and the run's second attempt passed all five jobs at 11:48Z, publishing the release page (`v0.1.0`, "InterWeave 0.1.0", not a pre-release, on 71961578) with the signed APK `interweave-0.1.0-arm64-v8a.apk` (SHA-256 `f08e101fc7892719c5ab3c685700d337c209fe098aa8595223133fcbb18b541e`; the signing certificate's `a7f38b5e32aec4b8db0627950740ea98389a59dfb3c73844546f12a038d026e1`, the same for every release), the Linux archive `interweave-0.1.0-x86_64-unknown-linux-gnu.tar.gz` (`77fcc622473016a5232bf10783c67581b8404cdeb910a9cd29855412c67e5115`), `THIRD-PARTY-NOTICES-android.md` (`6ba37572895226c22fa004907f9aa7d887afb508897566b42afefc7b74fc073f`) and a `.sha256` asset beside each, the Android and Linux install, update and rollback sections, the "Made with Slint" badge and sentence, and the Android notices inline (Skia and skcms) — read from the page, the run and its hash assets by architect-cto on 2026-10-25. So the Android release run of ADR-0057 and the Stage 15 carry above (the Slint attribution on the public download page) are met by that page; no plugin package is attached as an asset of its own: the plugin's marketplace is inside the Linux archive (`claude-plugin/`, built by `packaging/claude-plugin/build.sh` at the release version and added with `claude plugin marketplace add`, as `tools/ci/release_linux_archive.sh` says), and §19's marketplace carry stays rust-services-dev's. The owner's two steps after a first release (`packaging/android/README.md` step 6) were done at 11:54Z the same day: the `release` environment holds `INTERWEAVE_RELEASE_CERT_SHA256` beside the four signing secrets and no variable, so `INTERWEAVE_RELEASE_FIRST` is gone (read by name from the repository API; a secret's value cannot be read back, so whether it equals the page's certificate SHA-256 shows at the next signing, which refuses a mismatch). Android's release is the project's own (ADR-0057): the tagged release run, the signed APK, its SHA-256 and the Slint attribution on the project's release page, updates by hand; no store listing exists and none is planned; the release run pins the Skia bindings' prebuilt archive by a committed SHA-256, and a silent fall-back to a source build is a failed run; and the android check job has read the same pin since devex-tooling's #566 (merged 2026-11-05, f03454a1), fetching the archive through the same script and failing on the fallback (ADR-0057 decision 4, A 2026-10-20 and A 2026-11-05; `tools/ci/skia_prebuilt.sh`, `tools/ci/skia-binaries.pin`). Carried here from Stage 16 (§19): marketplace distribution of the Claude Channel plugin and `--channels` with a published plugin — SPIKE-001 established only the development-flag path (2026-10-03), and a non-Anthropic channel needs that flag during the research preview; measured with the bridge's packaging before release — rust-services-dev's since 2026-10-20 (remit #320), the bridge, its package and SPIKE-001's carried measurements with it. Measured 2026-10-22 by rust-services-dev (SPIKES.md, SPIKE-001's carried measurement S19, Claude Code 2.1.286): the bridge's package, installed from the local marketplace `packaging/claude-plugin/build.sh` assembles, registers as a channel with the development flag only, and `--channels` refuses it as not on the approved channels allowlist. So marketplace distribution is met for the development-flag path. `--channels` with a published plugin stays carried. Read from the binary, not measured (SPIKE-001 fact 23): it needs Anthropic's remotely served allowlist to name the plugin for its marketplace, or an organisation's `allowedChannelPlugins` with `channelsEnabled: true`. Publishing was architect-cto's question, answered 2026-10-22 (the owner's priority of that day, the bridge a Claude Code user can rely on): the fleet's deployment takes the organisation path — the organisation owns its Claude Code settings on the host, so the allow entry is the deployment's to write — and no publication to Anthropic's remotely served allowlist is asked for now, since the plugin is one organisation's and carries no public listing; the question returns when a second organisation needs the channel, or if the organisation path cannot be made to work on the binary measured. The measurement is SPIKE-001's S22 (rust-services-dev, 2026-10-23): the organisation path works — the host's managed settings file naming the plugin in `allowedChannelPlugins` registers the channel with no development flag — with two residues named there: on the measured claude.ai login `channelsEnabled` is not read (read from the binary, S22 fact 32: it is consulted for a claude.ai Team or Enterprise subscription and for every login that is not claude.ai, which refuse any policy lacking `channelsEnabled: true`; the second branch measured 2026-11-03 on a placeholder API key, `false` and the list alone refused and `true` registering — SPIKE-001 S27, fact 59; A 2026-11-03, this said neither was measured — the subscription and a valid Console key still not, the latter inferred from the binary's reading of the login kind, so the install step keeps both keys), and the file was presented at its real path under a private mount and, since 2026-11-03, written into a container's own `/etc` by its root and read the same way (S27, fact 57; a fleet host's own `/etc` not written), a host's own `/etc` being root's to write at deployment.

The Linux archive's minimum platform (ADR-0065 decision 2, A 2026-10-25, the second of that day; architect-cto's ruling of 2026-10-25 in REPLY 01a1736d-9ab5 to p2p-network-dev's question 01a17366-34c8, from the owner's external review of `v0.1.0`): **the floor is glibc 2.35 on x86_64** — Ubuntu 22.04 and later, Debian 12 and later, Fedora 36 and later — and `v0.1.1`, a PATCH, is the first release that states it. Measured by p2p-network-dev on 2026-10-25, the SHA-256 of the archive checked first: `v0.1.0`'s archive, built on `ubuntu-latest` (a glibc 2.43 image by then), carries a `human-desktop` needing `GLIBC_2.43` (`acosf`, `atan2f`), an `interweave-human` needing 2.38 and a daemon, `transportctl` and `claude-channel` needing 2.34, so its GUI is refused before `main` on a 2.42 host while the three programs an agent's host runs without the GUI, the daemon, `transportctl` and the bridge (ADR-0055), start on any host at 2.34 or later; the same tree built by `tools/ci/release_linux_archive.sh` inside a glibc 2.35 image with the toolchain `rust-toolchain.toml` pins needs at most 2.35 in every program (`human-desktop` 2.35, the other four 2.34), each of the five starting in a fresh image of that glibc under `LD_BIND_NOW=1`, and p2p-network-dev's floor check, run over that build at 2.34, refuses `human-desktop`, the control that the check bites (the script's own self-test refuses a 2.35 fixture at 2.34 and a 2.43 one at 2.35). So `v0.1.1` is the owner's to tag: the archive job builds inside the floor image and p2p-network-dev's `tools/ci/check_glibc_floor.py` gates the published archive at 2.35, both on `main` with devex-tooling's #446 (fe6a85f0); the release page states the floor as the sentence above, rust-ui-dev's template with language-culture-en's English (#445); `packaging/linux/DEPLOYING.md`'s requirements line is owed the same sentence by p2p-network-dev (ADR-0065's implementation implications); `v0.1.0`'s archive is not replaced, its page gaining one line, the owner's as publishing is, that the GUI there needs glibc 2.43 and `v0.1.1` states the floor. A 2.34 image (RHEL 9 and its rebuilds) is a measurement of its own after the job builds in the floor image, never on `v0.1.1`'s path: a floor is what was built and checked, and if 2.34 builds, the next PATCH lowers it. The fleet's conformance rows that run from the release archive (ADR-0055, p2p-network-dev's REQUEST of 2026-10-25) run from `v0.1.1`'s. (Read since 2026-10-27 with the paragraph below: no `v0.1.1` was cut, and every `v0.1.1` in this paragraph, as it was written on 2026-10-25, names the release that carried the floor instead, `v0.2.0`, whose archive the conformance rows run from.)
The second release, `v0.2.0`, was the owner's tag on 32ade966 (the run 40568434157, 2026-10-27, every job passed, the tag made at 19:21Z that day; the page, published by the owner 2026-10-28 at 07:32Z, "InterWeave 0.2.0", with the APK `interweave-0.2.0-arm64-v8a.apk`, the Linux archive and its `.minisig` beside the `.sha256` of each — the first signed archive, ADR-0066 — and the notices file; the APK's and certificate's SHA-256 in `packaging/android/README.md`, the archive checked against `main`'s pinned keys and run through the control-plane cases in `packaging/linux/evidence/2026-10-28-v0.2.0-release-check.md`). It is a MINOR by ADR-0065 decision 3, its notes naming what moved (`interweave-human`'s carrier verbs, ADR-0055 5b's overlay entries, ADR-0052 rule 10, Stage 18 S7/S8, the card and key-change work, the signed artifacts), and its page states the glibc floor: no `v0.1.1` was cut, the floor's first statement riding this MINOR instead, which the paragraph above is read with.

**The first two published Android releases could not onboard a new user** (`v0.1.0` and `v0.2.0`, the two published when the defect was found, 2026-11-05; `v0.3.0`, published 2026-11-12, does, below; fixed on `main` by #569, below; found 2026-11-05 by p2p-network-dev-01 on the Pixel 9a at API 37, in j141's window on the owner's word, OBSERVATION 01a1aba7-300a; verified by architect-cto on `main` c9ba8c215 and at the two tags, which carry the same code; reproduced the same day on the Samsung A40 at API 30, the app's `minSdk`, so the defect was the release build's and not the API level's: `v0.1.0`'s APK, taken through Create, reached "Identity created" and was refused at its Continue with the same Storage refusal, `packaging/android/evidence/2026-11-05-samsung-a40-update-and-downgrade.md`, #570, p2p-network-dev-01's INFO 01a1ac5a-9727): a fresh install of `v0.1.0`'s or `v0.2.0`'s APK, taken through Create, ended in "the app could not save your identity", because the release build wrote no first-run profile: `apps/human-android/src/jni.rs`'s `provision`, which `Native.identityState` runs before Welcome, wrote the stand-in profile under the debug-only `dev-stand-ins` feature and nothing otherwise, so Create's seal (`android-platform/src/onboarding.rs`'s `seal`) refused at its first step, the profile load, with no `config.yaml` to read; profile-config's `provision_embedded`, which `android-platform/src/stand_in.rs` named as what replaces the stand-in, was called only from tests (its own crate's and the embedded transport's) and from no production code. Onboarding itself asks `start_identity` with `FirstRun::Refuse` in every build on purpose (`onboard.rs`), so the `dev-stand-ins` choice between `Create` and `Refuse` in jni.rs's `identity`, which only the service start reaches, was not on the failing path, and flipping it would have fixed nothing: the missing profile was the whole cause. The control was the debug APK, which creates identities on both phones (every device run on `main` before 2026-11-05 was a debug build; the A40 record of 2026-11-04 says the release was not measured, and the A40 record of 2026-11-05 above measured it). **Fixed on `main` by #569** (rust-ui-dev-02, merged fab74dd40, stamped 2026-11-05T17:39Z): `provision` calls android-platform's `provision_profile` in every build, which calls `provision_embedded`; the stand-in document is gone; the Gradle release build's `verifyReleaseNative` refuses a release library that does not carry the first-run writer's marker (`EMBEDDED_DOCUMENT_MARKER`), so `v0.2.0`'s library would not pass it; `apps/human-android/README.md`'s status sentence and `identity`'s comment, which asserted the old behaviour, were corrected there (architect-cto's DECISION 01a1abb3-22f5). What that fix measured: a fresh install of the RELEASE variant of 9aba4c441, its head when measured (the merged head differs from it only in docs and the marker constant; aligned and signed with a test-only key, since the release key is the owner's) onboarded on the A40 at API 30 and the service started on the first-run document (`apps/human-android/device-runs/2026-11-05-samsung-a40.md`); what it did not, then: the release key's signing, Restore on a release build, an update in place from `v0.2.0` onto the fixed release, and the Pixel 9a at API 37. **Two of those four were measured on 2026-11-08** by p2p-network-dev-01 with the owner at the phones, `packaging/android/evidence/2026-11-08-v0-2-1-release-gate.md` (the device half of the next release's gate that can run before the cut — named `v0.2.1` when the record was taken, `v0.3.0` by the owner's word below — step 1 of fabric-coordinator's phone order of that day): the RELEASE variant of `main` 4c4cf3587, built as `release.yml` steps 2–4 build it and aligned and signed with a test-only key, taken on a fresh install through Create and, after the app's data was cleared, through Restore from a test-only 24-word phrase the host had checked against its PeerId, on the Pixel 9a at API 37 and the Samsung A40 at API 30 — every Continue sealed and started the service (`start answered 0`, which a release build answers only once the identity record exists; no identity-write refusal logged), and R3 showed the PeerId the host derives from the same phrase, the owner reading a fragment at each end (the first 12 and last 6 characters on the Pixel, 8 and 8 on the A40, never the whole). Left by name, the two the record cannot reach: the release key's signing, which the release run checks (`tools/ci/release_android_apk.sh`) and which changes nothing the native library does; and the update in place from `v0.2.0` onto the fixed release, and that a phone so updated then onboards, which needs `v0.3.0`'s published APK — Android refuses any signer but the release key over `v0.2.0`, and `release.yml` signs only on a tag, while a hand-signed APK outside it would break ADR-0057 decision 1 (the APK is signed by the project's Android key in the tagged release run) and pass by ADR-0066's check of the tag before the sign job — and so runs on the published asset straight after the cut (architect-cto's ruling of 2026-11-08, REPLY 01a1ba06-bafa to p2p-network-dev-01's QUESTION 01a1ba06-1145: Restore on the release build and the Pixel 9a at API 37 gate the cut, the update in place does not), a post-cut case of its own and not the Validate row's update half: a `v0.2.0` install holds no identity, so that run can show the package updating in place across the fix and the updated phone then onboarding, and nothing of the same PeerId from the same store, which stays on the baseline rule below, from `v0.3.0` to its successor. The record also names what it does not show beyond those two — that the restored identity is reachable from a peer, since the start says the runtime is up and not that a peer met that PeerId, and what the person saw after Continue past the next screen's title, the window being `FLAG_SECURE` — and what it left on the phones: both carry that test-signed build with the TEST identity, and a build under any other signer needs an uninstall first. By ADR-0065 decision 2 the fix alone corrects behaviour and changes nothing a previous version's peer, client, profile or script relies on, so on its own it would be a PATCH, which is what architect-cto recommended to the owner on 2026-11-05 as `v0.2.1`; but the release carries `main` since `v0.2.0`, and three of its surfaces move the number by decision 4, read against the `v0.2.0` tag on 2026-11-08: the human store's schema rose from 10 to 13 (`crates/human/store/src/schema.rs`, migrations v11 to v13), and a `v0.2.0` build refuses to open a store written at 13 (`migrate` refuses a higher `user_version`), which is decision 4's "a change that a conforming reader of the previous release cannot take" — the store is decision 2's public API, so the raise is MINOR before `1.0.0` and said in the notes as breaking; IPC v2's negotiated minor rose from 2.11 to 2.12 (`crates/api/ipc-protocol/src/version.rs`'s `IPC_MAX_MINOR`); and the IPC schema `peer-list` rose from 1.1.0 to 1.2.0 for `last_seen_ms` (`admin-status` stayed 1.1.0 at that reading: its `events_dropped_total` gained a description and no minor, `LOCAL-IPC.md`). Two more moved after that reading and before the cut, with #613 on 2026-11-10: IPC v2's negotiated minor rose again, to 2.13, and the IPC schema `admin-status` rose from 1.1.0 to 1.2.0 for `ipc.events_refused_total`, served on a connection that negotiated 2.13 or later (`LOCAL-IPC.md`'s `admin.status` row, ADR-0026 A 2026-11-10); both are additive, a `v0.2.0` client negotiating its own minor and reading the 1.1 block unchanged, so the number stands. **The release is `v0.3.0`** (the owner's word of 2026-11-08 on the reading of that day; the profile-format marker stays 3 and nothing found breaks a `v0.2.0` peer on the wire), its notes naming the store raise as breaking, the IPC minor from 2.11 to 2.13 and the `peer-list` and `admin-status` schema minors; the cut is the owner's act, and its order is the owner's word of 2026-11-10: the tag follows the merge of #613, which carries the last of what the notes name and reached `main` that day at e4b58c7b6. **The tag is `v0.3.0` on c0bbe40a9**, the owner's, made and pushed 2026-11-11 at 12:43Z, the third release and the first signed by the second tag key (7FB9C27BAA313CAE4C1F9485ACCFA5D9BC9B4F61, pinned by #621 after the first key's passphrase was lost, ADR-0066 A 2026-11-10): `tools/ci/release_verify_tag.sh v0.3.0 c0bbe40a9becf3d0a862df6066b044063a776019` passed against that commit's own pin, which is `main`'s. Between #613 and the tag, `main` took what the notes also name (#615, #617, #618, #619) and the pin (#621), with a spike's record (#612) and documentation (#616, #620) the notes do not name; #608, #622 and #623 after it are tests and one ui-model setter. The release run 43022897948 started on the push and all six of its jobs passed: the tag check, the APK build, the archive and the archive's run at glibc 2.35 on 2026-11-11 by 12:55Z, and, once the owner had approved the `release` environment, the APK signing on 2026-11-12 at 12:23Z and the publish job after it. The page, "InterWeave 0.3.0", was published 2026-11-12 at 12:24Z with eight assets: the archive `interweave-0.3.0-x86_64-unknown-linux-gnu.tar.gz` (SHA-256 b58f27d4919b57d1f14d6926bb3b1d769aa09e1f6c5fbd7f4c5e3b50dfb148b9) with its `.minisig`, `.sha256` and `.sha256.minisig`, the APK `interweave-0.3.0-arm64-v8a.apk` (3b89be89c161fd4ed372fbacf22b627c11fe21701e6405dbc45b9be410553c5e) with its `.sha256`, and `THIRD-PARTY-NOTICES-android.md` (8bcf9cc508c4b86e5b9b337419b15f56aaaa288fbf0409c39866732073781975) with its `.sha256`. Read from the page by architect-cto that day: the three downloaded files hash to what their `.sha256` files state, and the archive's `.minisig` and its `.sha256.minisig` both verify against the archive key the tagged commit pins (`packaging/release-keys.toml`); not read there by architect-cto: the APK's signing certificate, whose SHA-256 the page states, which the run's signing job holds to the release key's fingerprint (`tools/ci/release_android_apk.sh`) and which the device record below reads from both APKs with `apksigner verify --print-certs` as one signer, `a7f38b5e32aec4b8…`, the value the page states and `v0.2.0`'s; and an install of the archive from the page. **The post-cut case named above ran the same day**, p2p-network-dev-01's with the owner at the phones, `packaging/android/evidence/2026-11-12-v0-3-0-update-in-place-from-v0-2-0.md` (#640): on the Pixel 9a at API 37 and the Samsung A40 at API 30, each first cleared of the app, the published `v0.3.0` APK installed over the published `v0.2.0` in place (the installer's `Success`, `versionCode` 2 to 3, one signer before and after, the first-install time kept), and each phone so updated was taken through Create, whose Continue sealed and started the service (`start answered 0`) on the release key's build, which the 2026-11-08 record could show only on a test-signed one. That measures the two the 2026-11-08 record left by name; what the run does not show, its own list naming more: the same PeerId from the same store across an update, which stays on the baseline rule below; that the identity it made is reachable from a peer; Restore on the release key's build, which ran on the test-signed build only; and whether the service runs in the foreground once the activity leaves. What the defect does to the Android update/reinstall Validate row (`packaging/android/README.md`'s "What the tests show", its two results and the two device records under `packaging/android/evidence/` p2p-network-dev-01's, on `main` by #570): its downgrade case is MET on both phones (`v0.1.0` over `v0.2.0`, with and without `-r`, refused as `INSTALL_FAILED_VERSION_DOWNGRADE`, `v0.2.0` staying installed) and its update-in-place case is met for the package on both (`versionCode` 1 to 2, the first-install time unchanged, one signer) and NOT RUN for the same PeerId from the same store, since neither release can hold one. **The baseline rule for that half:** a Validate case that updates "the previous release" needs a previous release that can hold the state the case follows, so its baseline is the first published release that onboards a new user — `v0.3.0` above, cut 2026-11-11 and published 2026-11-12 — and the half runs from that release to its successor, on the test phone in the next window; it is a limit of this row by name until then, never a case run against `v0.2.0`. The owner's versioning word of the same day, given in p2p-network-dev-01's session at about 15:33Z, "no need to maintain compatibility with 0.1.0", is ADR-0065's (A 2026-11-05): no later release owes `v0.1.0` anything, the word alone carrying the rule — the APK's failed onboarding occasioned it, so no `v0.1.0` APK install holds an identity a person made, and the fleet's installed `v0.1.0` Linux programs, which do hold profiles, are owed nothing by the same word — which is consistent with the baseline rule.

**The fourth release is `v0.4.0`** (the owner's word of 2026-11-18, in session: the release follows the merges of #712 and #714, both on `main` that day at ce09a6239; recorded before the cut, when the tag, the owner's act by hand under ADR-0066, was not yet made; made the same day, below). The version commit is p2p-network-dev-01's 4ca50d15f, cut from ce09a6239: the workspace version 0.3.0 to 0.4.0 with the lock's 57 workspace members, and the APK's `versionCode` 3 to 4. It is a MINOR by ADR-0065 decision 3, and its notes name one change as breaking: `transport.connection_policy.address_backoff_max` defaults to 30 s where `v0.3.0` had 5 minutes (#674, ADR-0011 A 2026-11-14) while the composition root still refuses the key off its default, so a profile that spells out the old default starts under `v0.3.0` and is refused at start under `v0.4.0`, among them one copied from `v0.3.0`'s own `architecture/config/examples/internet-reachability.yaml`, which wrote `address_backoff_max: 5m` (line 17 at the tag; the example and the schema's default say 30 s on `main`); no packaging file writes the key (p2p-network-dev-01's reading, REPLY 01a1ef63-91c9, correcting the first, which had missed `architecture/config/`; the example at the tag read by architect-cto). Read by architect-cto on `v0.3.0..ce09a6239`, a diff of the public surfaces and not a line audit: no file under `architecture/contracts/schemas/` or `fixtures/` changed, the IPC minor stays 2.13 and the store's schema 13, so a `v0.3.0` store opens unchanged and nothing found breaks a `v0.3.0` peer on the wire. What the notes name beside it: one direct data-plane connection per peer held open and pinged (#657, #666), the redial of a returned peer within 30 s (#674), the retry ladder after the loss of a connection that held (#709, ADR-0011 A 2026-11-17), a peer held through two relays retried at the first admitted circuit (#685), the stop that refuses inbound direct and hands each session its queue, the embedded binding's included (#709, #717), the direct global ingress bucket honoured from the profile where `v0.3.0` refused it (#717), `interweave-human` as an automated client (#701), the bridge's stale-lease reply tokens (#706), and `rusqlite` 0.42 for RUSTSEC-2026-0502 (#637). **The tag is `v0.4.0` on 1b2858449** (#718's merge, which carries the version commit and this record), the owner's, made by hand on 2026-11-18 at 17:05Z in the owner's own account with the tag key 7FB9C27BAA313CAE4C1F9485ACCFA5D9BC9B4F61, the tagging script prepared there by fabric-coordinator, who did not run it: `tools/ci/release_verify_tag.sh v0.4.0 1b285844952b0bacee8867fdab69714ea98be765`, the check the release run makes, exited 0 naming that signer, run by fabric-coordinator in that account after the push (REPLY 01a1efa0-394a) and by architect-cto from `origin` the same day against `main`'s pin, which is the tagged commit's. The release run 44354889876 started on the push and all six of its jobs passed between 17:06Z and 17:22Z that day, read by architect-cto from the run: the tag check, the APK build, the archive and the archive's run at glibc 2.35, and, the owner's account having approved the `release` environment, the APK signing and the publish job. The page, "InterWeave 0.4.0", was published 2026-11-18 at 17:21Z with eight assets: the archive `interweave-0.4.0-x86_64-unknown-linux-gnu.tar.gz` (SHA-256 22108168ae5c29a7336015f83eb9b0164efc77993c63ab8c819704cd0f65a2e9) with its `.minisig`, `.sha256` and `.sha256.minisig`, the APK `interweave-0.4.0-arm64-v8a.apk` (7166e88f06700ea2a45cd0a99423a879d9292e19987f4055574a6d54a4076d5c) with its `.sha256`, and `THIRD-PARTY-NOTICES-android.md` (495c9546807f988ec33a2bb2dba961b387f857a37ce6bc91e103341c252451c3) with its `.sha256`. Read from the page by architect-cto that day: the three downloaded files hash to what their `.sha256` files state, and the archive's `.minisig` and its `.sha256.minisig` both verify against the archive key the tagged commit pins (`packaging/release-keys.toml`); not read there: the APK's signing certificate, which the run's signing job holds to the recorded SHA-256 (`tools/ci/release_android_apk.sh`), and no program of the archive was run. Still owed, a dated note here when it is run: the Android update in place from `v0.3.0` — the baseline the row above names — on the test phone in the next window. **2026-11-23: run on the Pixel 9a (API 37), and the PeerId is the same after the update.** p2p-network-dev-01, with the owner at the phone (`packaging/android/evidence/2026-11-23-v0-4-0-update-in-place-from-v0-3-0.md`): over the published `v0.3.0` with an identity made by Create, the published `v0.4.0` APK installed in place (`Success`, versionCode 3 to 4, one signer, the first-install time kept), the updated app started its runtime with no onboarding, and the owner read the same PeerId in the app before and after. Its limits, by name, are in §30's note of that date.

Carried here from Stage 18 (§21, the owner's word 2026-10-11): the Windows binding — the named pipe behind the non-Unix stub, its ACL model and peer identity (§16 (9), §18 (12)) — with its socket-spoofing tests, and the BSL-1.0 decision that waits for it (`clipboard-win` and `error-code` through `arboard`, admitted nowhere until Windows is built). The standard-v1 release matrix is Linux and Android (the owner's word of 2026-10-28, the opening record above): `packaging/windows` is conditional on a Windows runner and the binding, and macOS, which this stage once owed a runtime-directory rule (`ProfilePaths::resolve` fails without `XDG_RUNTIME_DIR` by design — §16 (9), `LOCAL-IPC.md` §Platform scope of the v1 build) and a runner, is postponed with it, indefinitely, an option after the whole plan is complete; both stay carries held by architect-cto by name with no date, and the v1 build claim is Linux and Android. `human-client-packaging.md` §9's release-candidate rows read with this paragraph: its Windows and macOS rows are postponed with the carry above.

**Met (2026-11-21; the closing record).** Stage 19 closed on the owner's
word of 2026-11-21, given in session ("close 18 and 19 on named
carries, keep 22 open") after architect-cto's census of this section
read at `main` 68f856f41, having run beside Stages 17 and 18 from
2026-10-20. Four releases were cut in it from signed tags, `v0.1.0`,
`v0.2.0`, `v0.3.0` and `v0.4.0`, each a Linux archive and an Android
APK under ADR-0057 and ADR-0065, and from `v0.2.0` under ADR-0066:
`v0.1.0` was cut before that record, its archive the one release with
no signature of its own and its tag signed with the owner's personal
key (ADR-0066, A 2026-11-10). No store listing exists and none is
planned. The gate reads every Validate row as a green test on
`main` or a limit naming its reason, and every carry as met or
re-carried here.

The Validate rows:

- **Service/autostart lifecycle; uninstall semantics** (p2p-network-dev):
  met, `tests/desktop-e2e/tests/user_units.rs`, run by CI against the
  installed units; no login is shown, a limit `packaging/linux/README.md`
  words.
- **Fresh install, upgrade, rollback, PeerId preservation, the recovery
  drill** (rust-ui-dev): each has its test in
  `tests/desktop-e2e/tests/human_app/release.rs`, green in CI against
  the workspace's build. Limit: as this record was written no run of
  them against a released archive was on `main`, CI leaving
  `INTERWEAVE_PACKAGE_BIN` unset; "against a packaged build" in the
  split above was therefore not met by CI. The run against `v0.4.0`'s
  archive is rust-ui-dev-02's (their j131, REPLY 01a20016-8756), carried
  below. The rollback axis holds one previous build, no published
  release among them, and no older `human-desktop`. The start-up
  refusal screen the rollback and drill rows cite landed in this stage
  (`tests/desktop-e2e/tests/human_app/refusal.rs`), so the limit "until
  it lands" above ended with it.
- **Profile/config migration** (rust-ui-dev): limit, in rust-ui-dev-02's
  words: upgrade is proved over the committed previous-build tree,
  whose formats are this build's own. No tree with an older format is
  on the axis, so an upgrade across a format change is proved for each
  artefact in isolation (the store's migrations in `crates/human/store`,
  the profile-format marker), not end to end.
- **Android update/reinstall** (p2p-network-dev): the downgrade refused
  on both phones (2026-11-05), the package updated in place from
  `v0.2.0` to `v0.3.0` (2026-11-12). Limit: the update in place from
  `v0.3.0` to `v0.4.0`, the same PeerId from the same store, was not
  run by this record for want of a phone window; `v0.4.0`'s APK was
  published on 2026-11-18 and the case needs nothing else
  (p2p-network-dev-01, REPLY 01a20022-eccf). Carried below (A
  2026-11-23: run on the Pixel 9a that day, the PeerId the same after
  the update; §30's note of that date has it with its limits). Not run on
  Android by its own records: Restore on a release-key build, and the
  foreground service after the activity leaves.

The items carried here, met: the SIGHUP carry and the units' CI cover
(Stage 13); the Android release run, the Skia archive pinned by
checksum, and the Slint attribution on the release page (ADR-0057,
Stage 15); the plugin from a marketplace on the development-flag path
(Stage 16); the glibc 2.35 floor, built and gated, with
`packaging/linux/DEPLOYING.md`'s requirements sentence, which the
paragraph of 2026-10-25 above called owed and which is on `main`.

**Carried by name.** To §30, the one stage open after this close, held
by the lane named and not by that stage's own gate:

- the run of the host Validate rows against `v0.4.0`'s archive
  (rust-ui-dev-02);
- the Android update in place from `v0.3.0` to `v0.4.0`
  (p2p-network-dev-01), ordered on the Pixel the owner gave on the day
  of this record (DECISION 01a20025-e80d); run there on 2026-11-23
  (A 2026-11-23, §30's note of that date).

Held with no date, a row of no stage's close:

- **`--channels` with a published plugin** (Stage 16): a
  Team/Enterprise subscription login and a valid Console key not
  measured, the owner's account holding both; a fleet host's own
  `/etc` never written, root's at deployment; the remotely served
  allowlist not asked for (rust-services-dev-02, REPLY 01a20022-daad).
- **Client autostart of the daemon** (Stage 15, §18 (9)): an option the
  owner may ask for (`packaging/linux/README.md`, the ruling of
  2026-11-03); the service/autostart lifecycle row it was carried to
  is p2p-network-dev's, and who builds a client-side launch is decided
  when it is asked.
- **`flock` on NFS homes** (Stage 13, p2p-network-dev's): a stated
  limit by reason in `packaging/linux/README.md`, owing no work.
- **The Windows binding with the BSL-1.0 decision, the macOS
  runtime-directory rule and runner, `packaging/macos` and
  `packaging/windows`**: postponed on the owner's word of 2026-10-28,
  an option after the whole plan is complete, held by architect-cto
  (matrix row C-04).
- **The one line on `v0.1.0`'s release page**, that its GUI needs glibc
  2.43: the owner's, and not on that page when this record was written.

**ADR-0034 §7's release gate is no row of this stage.** Whether
configured Kademlia entries ship default-enabled is still undecided;
all four releases compose Kademlia only from an entry stating `enabled:
true`, which is what validation enforces, and that decision stays the
owner's, separate from this close.

No P1 or P2 finding is recorded in this section. The status value
moves with §21's record of the same day to
`stage-22-several-user-identities`.

**2026-12-11, what the gate has and lacks: a census of ADR-0034 rule
7's evidence.** By p2p-network-dev-02 on architect-cto's request
(REPLY 01a265be-e359, their j168), with the tests it built on `main`
by #886 at 7e1ffc0ff. The census is theirs and their runs are theirs:
every package holding a Kademlia test run whole on one host, 1,545
passed and 1 failed. Read by architect-cto on `main`: that the tests
named below as new are in the tree, and the two "not implemented"
rows. The gate stays undecided and the refusal of an implied
`enabled` is unchanged; this note is the evidence the owner's decision
is brought with. The requirements are SPIKE-003's expected evidence
(`SPIKES.md`) and ADR-0034 rules 5 to 8.

- *Held by a test on `main`, no gap named.* The marks are the
  census's; the cases beside them were found by name at eb3a5f5fa by
  the reviewer that judged this note's first review for architect-cto,
  read and not run.
  - The namespace from `network_id`:
    `the_namespace_matches_every_frozen_vector`,
    `two_network_ids_never_mix`.
  - Client and server semantics:
    `a_trusted_server_routes_and_a_client_never_does`.
  - A peer a router names that trust denies never connecting:
    `the_gate_refuses_the_walks_dial_to_a_stranger`,
    `hostile_routers_seat_no_stranger_and_their_poison_costs_its_address`.
  - Targeted lookup on fresh exact server evidence alone:
    `an_eligible_targeted_lookup_issues_the_query`,
    `each_targeted_conjunct_refuses_alone`.
  - Observations superseded:
    `a_fresh_capability_observation_supersedes_the_earlier_one`,
    `a_peer_that_stops_advertising_the_server_protocol_loses_its_seat`.
  - Record writes stored nowhere:
    `a_trusted_routers_record_and_provider_writes_are_counted_and_stored_nowhere`,
    `inbound_record_writes_are_counted_never_stored`.
  - The implied default refused and a stated one composed, the refusal
    naming the gate and both ways out:
    `kademlia_runs_on_a_stated_enabled_and_an_implied_default_is_gated`,
    `the_gated_default_refusal_names_the_gate_and_both_ways_out`,
    `composition_refuses_an_implied_kademlia_default_and_runs_a_stated_one`.
  - Seed-source and cross-field parsing:
    `every_seed_source_must_be_an_enabled_provider`,
    `a_default_breaks_a_cross_field_limit_as_surely_as_a_written_value`,
    `the_results_to_bucket_cross_field_rule_is_enforced`.
- *Held, with a stated limit:*
  - An observation granting no trust, which the census marked held
    with no gap: near cases only
    (`an_identify_leaves_one_server_observation_for_a_trusted_peer`,
    where a stranger's Identify leaves nothing, and the untrusted
    conjunct of `each_targeted_conjunct_refuses_alone`). No case was
    found that gives an untrusted peer server evidence and reads that
    it stays unadmitted.
  - `enabled: false`: `a_disabled_profile_answers_no_kademlia_command`
    and `a_disabled_profile_advertises_no_dht_protocol`; dial silence
    is not asserted.
  - `BucketInserts::Manual`: no case isolates it, and none where it
    changes an outcome was found, the driver revalidating every
    insertion.
  - The bootstrap count: `bootstrap_is_spaced_and_keyed_to_self` and
    `an_implicit_query_is_announced_once_and_settled_by_name`, unit
    and synthetic, not over the wire.
  - Behaviour dials through the root gate: both ceilings in
    `the_gates_own_tickets_fill_both_ceilings_for_a_behaviour_dial`
    and the held connection slot in
    `a_walks_established_dial_holds_its_connection_slot_until_it_closes`,
    new with #886; dial volume by query class is measured in SPIKE-003
    alone.
  - The effective target and the no-progress backoff:
    `exploration_rests_at_the_effective_target`,
    `a_small_overlay_backs_off_to_the_cap`,
    `no_progress_backs_off_to_the_cap`, logic only.
  - ADR-0009's constraints: EndpointId and ChannelId in the DHT by the
    absence of a record API, not by a case.
  - The adversarial set, the six cases of
    `tests/security/tests/kademlia_adversarial.rs`, where no case
    makes the driver fail and then reads the data plane (rule 8).
- *Twenty nodes at the default bounds:* new,
  `tests/kademlia/tests/twenty_node_convergence.rs`, three runs,
  each converged in 42 to 67 s with the provider's clock run ten
  times fast. It passes with exploration switched off: libp2p-kad's
  implicit bootstrap does the converging, so no production test shows
  the provider's own exploration expanding the routing table.
- *Failing on that host:*
  `a_small_trusted_overlay_becomes_healthy_through_the_port`
  (`tests/kademlia/tests/overlay_health.rs`), 50 of 50 there and
  green in CI, unchanged since 2026-09-25; the cause is not found
  (their j169).
- *Not implemented when the census was taken, and since changed (the
  note of 2026-12-13):* the `Snapshot` command and response (no such
  command in `kademlia-control-api` or the driver; it stays absent,
  the status block answering it); server mode consuming AutoNAT or
  relay evidence (`crates/discovery/kademlia/src/health.rs` then
  capped server mode at `Degraded` "before Stage 11", and nothing fed
  a verdict or a reservation into Kademlia's mode or health; it now
  reads both strong classes).
- *No test, and none buildable on one host today:* disjoint paths and
  several seeds reducing capture, which needs a router that lies in a
  topology where capture happens without them (SPIKE-003 found none
  at nine routers); real NAT, loss and latency behind a convergence
  figure; SPIKE-004's deferred limits under the server-mode evidence.
- *Vacuous:* a build without Kademlia refusing `enabled: true`, no
  reduced build existing.

Open with architect-cto from the census, each a decision before the
gate can be put as passable: whether the status surface stands in for
`Snapshot`; whether a production counter of dial volume by query class
is owed; and the go for server mode to consume Stage 11's evidence,
which changes behaviour and rests on SPIKE-004's four deferred limits.

**2026-12-11 (ii), the three ruled by architect-cto.** The first and
the third owed code, not built as this note was written and
p2p-network-dev's to build after the `v0.5.0` cut (both built since,
the note of 2026-12-13); the second owes none. None moves the refusal of an implied `enabled`.

- *`Snapshot`.* The status surface as built did not stand in: it
  carried one Kademlia value, the count of dropped record writes. The
  carrier is ruled to be the status read all the same, and the command
  is withdrawn (ADR-0009 A 2026-12-11, `kademlia-integration.md` §3):
  the seven fields were owed as a Kademlia block of that read, absent
  with Kademlia off, and owed before the gate is put as passable.
- *Dial volume by query class.* No production counter is owed. The
  item is SPIKE-003's expected evidence and the spike met it (K23),
  with the limit it found: the dial hook names no query, so the figure
  is exact only while one class is in flight (F13). What production
  owes is `kademlia-integration.md` §16's list, which counts queries
  by class and behaviour dials by outcome, and §22's criterion 7,
  which asks that the root gate's limits apply to those dials and is
  held by #886's cases. Whether §16's three behaviour-dial totals are
  all on a surface was not read here.
- *Server mode and Stage 11's evidence.* The go is given, for what
  `kademlia-integration.md` §14 already states and no more: the
  provider's health reads the two strong classes from the neutral
  `ConnectivitySummary` (`direct_inbound` verified public, or an
  active relay reservation), and a server-mode provider with neither
  stays `Degraded` with `server_reachability_unverified`. It changes
  the health a provider reports and nothing else: the mode stays the
  operator's (ADR-0009's revisit conditions name automatic promotion),
  weak hints are not promoted, and evidence that lapses returns the
  provider to `Degraded`. SPIKE-004's four deferred limits are not
  discharged by it: they bound what a strong class means outside the
  measured matrix, and whether that is enough for the default is the
  owner's at the gate (ADR-0034 rule 7).

**2026-12-13, the two pieces built (p2p-network-dev's j170).** Both
pieces the note of 2026-12-11 (ii) left owed are in the code. Neither
moves the refusal of an implied `enabled`, and neither puts the gate
as passable: that stays the owner's.

- *The Kademlia block.* The runtime's status read carries the seven
  fields and the admin socket serves them as `admin.status`'s
  `kademlia` member at IPC 3.1 (ADR-0009 A 2026-12-13, `LOCAL-IPC.md`
  A 2026-12-13). Held by
  `crates/transport/libp2p/tests/kademlia_status.rs` (the block absent
  with Kademlia off and present in both modes with it on; the routing
  counts; queries and held dials in flight, then zero), by the
  composition case
  `the_admin_status_carries_the_kademlia_block_at_three_one`
  (`crates/transport/composition/tests/admin.rs`), and for 3.0 against
  3.1 by `the_kademlia_block_is_served_at_three_one_only`
  (`ipc-protocol`) and
  `a_status_carries_the_kademlia_block_at_three_one_only`
  (`ipc-server`). The `Snapshot` command stays absent, as ruled.
- *Server mode and Stage 11's evidence.* `health.rs` no longer caps
  server mode. It reads the two strong classes from
  `ConnectivitySummary`, `direct_inbound` verified public or one
  active reservation, which composition hands the provider with each
  state publish (`publish_state`, from the status that publish
  reads), which also follows each round the driver's tick runs, and
  from `first_round`'s own status read, before the first round and
  before any publish. The read after a tick's round is there because the
  libp2p runtime queues its relay events under the base-capacity rule
  (`buffer_informational`) and can drop one when its outbox has no
  base room. A lapse returns the provider to `Degraded` either way,
  from that read when no event said so; the published health
  follows it at a later drain of the discovery manager. The mode is not
  touched. Held over real sockets for the relay class, gain and loss,
  by
  `a_relay_reservation_makes_a_server_mode_kademlia_healthy_and_its_loss_degraded`,
  with
  `without_evidence_a_server_mode_kademlia_stays_degraded_where_a_client_is_healthy`
  beside it, and the read after a tick's round by
  `a_lost_reservation_edge_degrades_server_mode_kademlia_from_the_round_read`
  (`crates/transport/composition/tests/kademlia_reachability.rs`).
  That last case withholds the whole event-driven announce through a
  test hook, more than the outbox can drop: it shows that read
  moves the provider's health, not a full outbox, and not in how many
  rounds.
- *Limits carried by name.*
  - §14's reason `server_reachability_unverified` has no carrier:
    `ProviderHealth` has no reason field, so the state is `Degraded`
    and no reason is shown.
  - An active relay reservation with no advertised address counts as
    strong: the summary counts active reservations, and §14's
    "advertised" is not read.
  - The AutoNAT strong class is held at unit level alone
    (`health.rs`): one host refuses loopback and private addresses as
    public, so no case reaches `verified_public` over a socket.
  - SPIKE-004's four deferred limits stand as the note of 2026-12-11
    (ii) left them.

## 23. Parallel workstreams

After Stages 1-3 are stable, implementation can proceed in parallel without violating dependency direction.

### Track A — network

```text
minimal libp2p
connection policy
direct v2
GossipSub
discovery
Kademlia
AutoNAT/Relay/DCUtR
TransportRuntime composition
```

### Track B — human application

```text
HumanChatV2
retention
SQLite store
transport-client
ui-model
Slint
```

### Track C — integrations/platform

```text
IPC
Claude Channel
desktop composition/packaging
Android platform binding
MCP host bridge: pull delivery mode
```

**MCP host bridge: pull delivery mode (A 2026-10-07; the owner's decision on p2p-network-dev's question from #221).** ADR-0001's top layer is an MCP host and the Channel push is one delivery mode; ADR-0002 adds the pull mode — one `receive(max)` tool over `events(max)` through one bounded pull queue that drops nothing (full, the drain pauses and the daemon's bounds decide), `--delivery push|pull` required, one mode per process, content and meta shared; ADR-0023 gains the eighth tool for pull mode (`CHANNEL-EVENT.md` §Delivery, `TOOL-SURFACE.md`, `LIFECYCLE.md`). Owner: p2p-network-dev (the tool in `channel-core`, the mode switch in `apps/claude-channel`, a scripted plain-MCP client in `tests/`; landed in #221 — from 2026-10-20 the `apps/claude-channel` half is rust-services-dev's, remit #320); the contract text architect-cto's. Lands as one PR, #221, not on Stage 17's path.

The tracks converge at the frozen `TransportRuntime` and `LocalDataSession` boundaries.

## 24. Canonical implementation milestones

### M1 — contracts and deterministic domain

```text
neutral contracts compile
configuration validation passes
pure policies/state machines pass
all frozen fixtures pass
SQLite retention/restart tests pass
zero network product behavior required
```

### M2 — authenticated local-network transport

```text
Noise/Identify substrate
root DialAdmissionGate
direct v2
GossipSub
EndpointId routing/directory
static/cache/mDNS discovery
```

### M3 — complete network engine

```text
Kademlia
AutoNAT v2
Circuit Relay v2
DCUtR
complete TransportRuntime
transport/local-client conformance green
```

### M4 — desktop product integrations

```text
daemon + IPC v2
transportctl
desktop human client
Claude Channel bridge
shared-PeerId multi-endpoint E2E
```

### M5 — Android and standard-v1 release

```text
Android embedded runtime
Keystore/recovery/backup hardening
Android/desktop interoperability
full adversarial matrix
platform packaging/migration
standard-v1 release gate green
```

## 25. Test placement rule

Use ADR-0045's placement model and this proof rule:

> **Put a test at the lowest layer that can completely prove the behavior.**

Examples:

```text
pure retention transition
  -> crate unit test

SQLite crash/restart retention
  -> tests/human-retention

Direct v2 concurrent retry over real libp2p
  -> tests/direct-v2

Desktop admin/data authority separation
  -> tests/ipc-v2 + desktop-e2e

Android Keystore / FLAG_SECURE / backup policy
  -> Android instrumented tests
```

Do not replace a required real-network/platform test with a mock-only unit test.

## 26. Stage activation rules

When a stage starts:

1. add only the relevant crate/test manifests to the root Cargo workspace;
2. keep application roots thin;
3. add/update fixtures and permanent tests in the same change as protocol behavior;
4. do not enable a higher-stage behavior behind a default feature flag before its lower-stage gate passes;
5. do not silently contradict an accepted ADR/contract to make implementation easier;
6. when empirical spike evidence invalidates architecture, amend the ADR/contract first;
7. keep the Git tree green at every stage boundary.

**When no stage is open** (recorded 2026-12-11, with Stage 22's closing
record, §30). Every stage of this plan may be closed at once, and the
status value then says so in the form the guards already read:
`stage-<N>-none-open`, the slug reserved and N the number the next
stage would take. The number is kept because two guards compare by
the value's number and expire a deferral or an exemption that names a
stage below it (`tests/transport-contract`'s error-contract matrix,
`tools/checks/check_domain_fns_are_called.sh`; each reads the slug
only to word its message); with every stage below N closed, expiring
them all is the right answer. README.md, IMPLEMENTATION.md and
AGENTS.md then each say "No stage is open." and name no stage as
open, which `tools/checks/check_stage_status.sh` holds (devex-tooling's
form of it, landed with this paragraph). From the same change that
check holds, whatever the slug, a status value one of the three quotes
in backticks to the manifest's own: a tightening of the open-stage
form too, which changed the outcome for no tree that existed. While
the value has that slug no record authorises a new package (`AGENTS.md`
§3): the work is what the closing records carry by name, defects,
review findings, dependency updates and releases. A stage opens as
before, by a record in this plan on the owner's word, which sets the
value to that stage's own slug in the same change.

## 27. Release interpretation of the old numbered phases

The historical phase numbers remain useful as scope labels:

- contract scope;
- minimal libp2p scope;
- discovery scope;
- connection-policy scope;
- daemon/IPC scope;
- Claude/human-client scope;
- security scope;
- operations scope;
- mandatory Internet-reachability scope.

However, **construction follows Stages 0-19 in this document**. In particular, connection/dial policy (Stage 5) precedes Kademlia (Stage 10) and mandatory Internet reachability (Stage 11), even though the older product phase table groups those concerns differently.

This ordering is normative because it ensures autonomous libp2p behaviours are introduced only after their security and resource-control boundary already exists.

## 28. Stage 20 — automated clients and the one-host deployment

Opened by this record on the owner's direction of 2026-10-19 (the
agents that build InterWeave use it as their transport) and bounded by
the owner's line of the same day: InterWeave stays a general-purpose
transport, for human-to-human communication as for anything else, and
the agents' coordination protocol does not enter this repository —
"different things, different layer". The stage ran **beside** Stage
17 and Stage 18 as §19's Stage 16 ran beside Stage 15, and closed the
same day (Met, below): the status value stays the lowest open stage,
and this section was the authorisation for its packages (§3 of `AGENTS.md`). The decision is ADR-0055; this
section is the construction order, the gate and the record. It is
numbered after §27 so that no citation of §23–§27 moves.

### Objective

What the transport promises an automated client — an agent, a bot, a
gateway, a test harness — stated as measured and proved by a
conformance suite, with the two offline identity verbs and the Linux
user units a deployment of many profiles under many accounts on one
host needs. InterWeave's part ends at the data socket's contract and
those facts; the protocol a deployment carries, its addressing, its
roster, its journal and its carrier process are the deployment's, and
for the fleet they are agent-fabric's by its own records.

### Prerequisites

None beyond what is on `main`: the daemon (Stage 13), IPC v2 `active`
(Stage 13), static bootstrap (Stage 9), the trust overlay (ADR-0028 A
2026-10-07). Stage 17's close is not a prerequisite, and nothing here
touches the human client.

### Activate

```text
packaging/linux                 (the daemon's and a client's user-unit templates; §22's service-lifecycle rows pulled forward for Linux only)
apps/transportctl               (two offline verbs: identity init, identity show)
tests/automated-client          (the conformance suite of ADR-0055 decisions 2 and 5)
architecture/clients/automated  (what the transport promises an automated client, and what such a client owes itself)
```

No new crate. `packaging/macos`, `packaging/windows` and
`packaging/android` stay §22's. No name of any coordination protocol
appears in any of the four.

### Implement in order

1. `transportctl identity init --profile <name>` and `identity show`
   (ADR-0055 decision 4): offline, under the profile lock, printing the
   PeerId and nothing secret; refused while a daemon holds the lock;
   `init` refuses an existing key; tests beside the other identity
   verbs. (Built on p2p-network-dev's branch at 8dddbbcf, five tests
   beside the file's nineteen for the earlier verbs, before this record
   landed.)
2. `tests/automated-client` (root suite, test-support only): two
   daemons on loopback with static bootstrap and mutual trust as a
   deployment renders them, and a generic test client that claims a
   configured endpoint and joins a channel; cases: a direct message B
   receives from A; an application receipt B's client sends after it
   has kept the message, reaching A's client (decision 3, the client's
   own); a send while B's lease is withheld answered
   `RemoteEndpointUnavailable`, retried under the same `message_id` and
   landing once inside the dedup window, and the same retry after B's
   daemon restarts landing as a second delivery the test client
   collapses by its own key (decision 2, the limit measured); a
   fan-out under one `message_id` to two receivers each landing once;
   A's daemon restarted under a live client (re-lease, re-join, the
   next message lands; `ShuttingDown` then `BackendUnavailable` both
   re-opened); a burst of 200 broadcasts with the delivered count read
   against the ingress bucket, and the same burst as direct sends
   landing whole through `Overloaded` retries; a loopback
   static-bootstrap dial, which no test on `main` exercised; a second
   daemon of the same account sharing a port (decision 5), and a port
   held by a plain socket without `SO_REUSEPORT` refusing the start
   (exit 1 on `EADDRINUSE`, a free-port start as the control); the
   cross-account refusal is carried as unverified until CI has a second
   account — measured on the host since, between two accounts: the
   cross-uid `SO_REUSEPORT` rule itself in one direction, uid 1022
   against a port uid 1016 holds with a daemon known to listen with it
   (the 2026-10-27 record under `packaging/linux/evidence/`, ADR-0055 A
   2026-10-27), and a held port refused in the other, uid 1016 against
   uid 1022's, whose holder's build was not read, so that record shows
   the refusal and not the rule (the 2026-11-04 record) — the CI case
   still owed. (Built on p2p-network-dev's branch: nine cases at 4db37607
   before this record landed, the tenth, the held port, added on #305's
   review; the suite reads the ingress bucket's constants
   from `interweave-transport-runtime` as a dev-dependency rather than
   restating them, which is the right direction for a conformance
   suite — `tests/support` stays out of production, the reverse is
   allowed.)
3. `architecture/clients/automated/AUTOMATED-CLIENT.md`: ADR-0055
   decisions 2 and 3 as a reader's document, each fact naming the test
   of step 2 or the contract that holds it, restating no constant; the
   loopback deployment's `config.yaml` shape; the pacing figures for
   fan-out. Written by architect-cto from the facts p2p-network-dev
   states with step 2 (written 2026-10-19 from their REPLY on
   4db37607 and f68b7b56; one fact new to the record, broadcast order
   not preserved, folded into ADR-0055 decision 2 the same day).
4. `packaging/linux`: `interweave-daemon@.service` and
   `interweave-client@.service` as systemd user units templated on the
   profile name, `Restart=on-failure`, the daemon stopped by SIGTERM
   with the grace it already honours, the client `After=` and
   `BindsTo=` its daemon, binaries from the account's own path, no
   system-wide install; a README that says how an account installs them
   and that a deployment's tooling may do it instead. (Built at
   f68b7b56: a clean stop in 0.19 s with the client stopping with it,
   the client starting with the daemon, both back 5 s after a SIGKILL,
   a taken port retried under the start limit; the client unit runs
   the deployment's program from the account's `libexec`, or a
   drop-in's `ExecStart`, and InterWeave ships none. Measured again
   2026-11-04 on the fleet deployment's live units in one account's own
   user manager, p2p-network-dev-01's run
   `packaging/linux/evidence/2026-11-04-gzcoord-units-and-cross-uid-port.md`,
   #554: a clean stop in 0.49 s, the client stopped first in 0.39 s and
   the daemon in 0.10 s after it; from the daemon's `Starting` line the
   daemon started in 0.025 s, the client in 0.050 s and the daemon was
   serving at 0.149 s; both units back 5.3 s after a SIGKILL, the daemon
   serving at 5.274 s, each figure from a quoted journal line;
   and a port another account held refused — exit 1 on `EADDRINUSE`,
   the unit retrying every 5 s, no socket of the asking account ever
   appearing — with the same profile on a free port listening as the
   control; single samples on a loaded host, no CI case, as before.)
5. The clause about mDNS in `AGENTS.md` §1, stale as this record was
   written (the multicast backend was built after Stage 9; this record
   corrected it) — done in the
   series that lands this section.

### Exit gate

(a) Steps 1–4 landed with their tests green on `main`, every fact of
decision 2 held by a named case; (b) the automated-client document
cites each; (c) the first external deployment, if one has run by the
close, is cited by its own record with the figures it measured — it is
evidence, never a condition, since the transport is general purpose and
no deployment's protocol is this stage's.

### Record

The owner's word closes it, as every stage. The `Met.` block names the
cases, the measured figures of decision 2 and what was carried.

**Met (2026-10-19; the closing record).** Stage 20 closed on the owner's
word of 2026-10-19 — given on the arming of the pull request that lands
this record, which is its approval on record, as Stage 16's was — the
day it opened beside Stage 17 by record (#305, bcfd515d, merged
4a607b2e; the same merge is ADR-0055's acceptance by the arming rule of
2026-09-27, the owner's word "Arm #305" of 2026-10-19), on the steps
above in order, all of them in that one pull request —
p2p-network-dev's lane, with ADR-0055, this section, the review-fix
text and `AUTOMATED-CLIENT.md` supplied by architect-cto on the way:
step 1 (`apps/transportctl/tests/identity.rs`, five cases of its 24:
`init_mints_a_key_and_show_prints_its_peer_id`,
`init_refuses_an_existing_key`,
`init_without_a_configuration_writes_the_default_key_file`,
`init_and_show_under_a_held_lock_are_refused` and
`show_without_a_key_is_refused_and_mints_none`; the other nineteen are
the earlier verbs'); step 2 (`tests/automated-client/tests/automated_client.rs`,
ten cases: `a_direct_message_lands_over_a_static_loopback_entry`,
`a_broadcast_on_the_channel_reaches_the_other_client`,
`an_application_receipt_reaches_the_sender_after_the_receiver_kept_it`,
`a_withheld_lease_is_retried_under_one_id_and_lands_once`,
`a_fan_out_under_one_id_lands_once_at_each_receiver`,
`a_daemon_gone_under_a_live_client_is_reopened_either_way`,
`a_burst_of_200_broadcasts_is_bounded_by_the_ingress_bucket`,
`the_same_burst_as_direct_sends_lands_whole_through_overloaded_retries`,
`two_daemons_of_one_account_share_a_port` and
`a_port_held_without_reuseport_refuses_the_start`); step 3
(`architecture/clients/automated/AUTOMATED-CLIENT.md`, every row of its
§2 naming its case or its contract); step 4 (`packaging/linux`: the two
user units and their README); step 5 (the mDNS clause of `AGENTS.md`
§1). The exit gate: (a) steps 1–4 are on `main` with CI green at the
merge (4a607b2e) and at the next (c9766159), and each fact of decision
2 is held by a named case or by the contract that states it, as the
document's §2 records row by row — in this suite where the suite
reaches it, elsewhere in the tree where an earlier stage already held
it, and by contract alone where no case asserts it (the 256 itself,
LOCAL-IPC.md; no durable broadcast, ADR-0020) — admission not delivery by the withheld-lease
case (a retry inside the window is accepted again and not delivered
again) with the receipt case showing what delivery takes; `no_route`
coarse by `tests/security`'s
`the_four_no_route_causes_are_byte_identical_on_the_wire`; no durable
broadcast by contract, with the broadcast-burst case showing only that
a dropped publish did not arrive within its three-second watch; the
256-event queue's refusal by the runtime's
`a_full_queue_refuses_rather_than_accepting_falsely`, a broadcast
dropping the oldest by the runtime's
`a_full_queue_drops_for_that_session_and_nobody_else`, the wedged
close by `ipc-server`'s
`a_silent_client_that_stopped_reading_is_closed_and_frees_its_slot` and
the lease lost with the keepalive-miss close by its
`unanswered_probes_close_the_connection_and_release_its_lease`;
the 48 KiB ceiling by `ipc-protocol`'s
`a_payload_past_the_ceiling_is_payload_too_large`; dedup inside the
window and the second delivery across a restart by the withheld-lease
case, the ingress bucket and the
silent drop by the broadcast-burst case, the whole landing of the same
burst as direct sends by the direct-burst case, `ShuttingDown` then
`BackendUnavailable` both re-opened by the daemon-gone case, the port rule of decision 5 by the two port cases, and the figures: 34–41 of 200 broadcasts
delivered over thirteen runs, each inside the bound the bucket's
constants give over the run's elapsed time (a later run 50 within
31–56 over 11.9 s); 200 of 200 direct sends landed, each once, through
632–686 `Overloaded` refusals over the thirteen runs and 568 in a later
one, about 84 s a run; broadcast order lost in one run of thirteen;
(b) the document cites each (its §2 table, a row per promise); (c) no
external deployment had run by the close, so none is cited — the first
is evidence under its own record when it runs, never a condition. The
status value does not move: Stage 17 stays the lowest open stage, and
the human client is untouched by this stage. ADR-0055 moves from
Proposed to Accepted in the series that lands this record, by the
merge named above.

**Measured, and carried as limits.** Every case ran on one host's
loopback, and under one uid until 2026-11-18: since then one case, the
cross-account port refusal below, has a second account in it when CI
runs it, the port's holder; the test and the daemon stay the
runner's, and every other case runs under one uid as before. Carried by name, from `AUTOMATED-CLIENT.md` §5
and decision 2: the cross-account port refusal rests on the kernel's
documented `SO_REUSEPORT` rule and was measured on the host, not in
the suite — between two accounts: the rule itself in one direction on
2026-10-27, with a holder known to listen with `SO_REUSEPORT` (ADR-0055
A 2026-10-27), and a held port refused in the other on 2026-11-04
(step 4's second record), whose holder's build was not read, so that
run shows the refusal and not the rule — the suite staying one uid as
decision 5 said then, so the CI case was owed
until CI had a second account. Since 2026-11-18 the refusal is a case
CI runs (ADR-0055 A 2026-11-18): `a_port_another_account_holds_refuses_the_start`
in `tests/automated-client`, ignored in a plain run and run by the
`rust` job's foreign-uid step (§21's decided (4)), the port's holder as
`nobody` and the daemon as the runner; the
holder is a `python3` with two `SO_REUSEPORT` sockets and so shows the
rule, with the same holder under the daemon's own account (the port
shared) and the released port (the same profile listens) as controls;
what stays a host record is the unit's retry and two daemons of two
accounts on one port; a second
host is measured by no test case of this repository on two machines
(ADR-0055
decisions 5b and 5c, ADR-0034 §7 untouched by either: 5b leaves
SPIKE-004's limits unchanged, and 5c accepts them, not discharged, for
the throwaway account of a two-host check and, since ADR-0055
A 2026-12-04, for one standing account, that host's operator; that
amendment carries the fabric's own record of one message each way
across 5c's two machines, with the hold, the redial and a broadcast
not run there; since ADR-0055 A 2026-12-05 one spike record of this
repository, SPIKE-004's public-VM row, measures a public listener on
5c's host over TCP, under a throwaway relay profile and not 5c's
mechanism); the second delivery of a
retry after the dedup WINDOW is by decision (ADR-0019) and measured
here only across the receiving daemon's restart; ordering across
senders is promised nowhere and measured nowhere; Byzantine resistance
among profiles and protection from same-uid code are outside the
transport's threat model as stated there. Step 4's figures — a clean
stop in 0.19 s with the client stopping with it, both units back 5 s
after a SIGKILL, a taken port retried under the start limit — were
measured on the host's user manager by hand (f68b7b56's record, and
again on the deployment's live units on 2026-11-04: 0.49 s, 5.3 s, the
held port refused) and no
CI case holds them: a unit is proved by a deployment's own run, and the
first deployment's record is where that lands. The refusal counts and
the durations of the two burst cases are samples that depend on the
client's retry step and the bucket's refill, not promises, as decision
2 says; the cases assert the delivered counts and the bound, nothing of
the timing.

## 29. Stage 21 — contacts, cards and the encrypted store

Recorded 2026-10-21 on the owner's direction of that day; the decisions
are ADR-0059 (a contact is built from a card the counterparty sends and
the person accepts) and ADR-0060 (the human store is encrypted at rest
under a key the platform seals). **The stage runs beside Stage 17,
Stage 18 and Stage 19 from the landing of this paragraph's amendment of
2026-10-21, on the owner's word of that evening** — the morning's "open
stage 21 after 17 closes", under which this section first landed
opening nothing, superseded that evening, with the stage's three lanes
idle on main and Stage 17 waiting on device runs and its closing
record, by "agents must work" on the proposal to run it beside (this
paragraph is that word's record); as §19's
Stage 16 ran beside Stage 15 and §22's Stage 19 runs beside Stage 17.
The status value stays the lowest open stage,
`stage-17-android-human-client`, and this record is the authorisation
for the stage's work (`AGENTS.md` §3): no new crate but the
command-line client under Activate, added to `[workspace].members` in
the change that creates it. The precedent's two constraints hold: no
`Proof::Stage(21)` deferral and no `stage-21` deadline is written while
the stage runs beside the open one, since the guards expire a deferral
only once the status passes it. It is numbered after §28 so that no
citation of §23–§28 moves. It takes over Stage 15's carry 11 (§18: a new conversation
by PeerId, the contacts UX and the owner's privacy review); ADR-0059
decisions 2, 3 and 6 are input to that review, which the owner answers
at the exit gate's (d).

### Objective

A conversation shows the counterparty's name because the counterparty
sent it and the person accepted it; every contact, route, conversation
and retained message is ciphertext on disk; and neither client can
reach the platform's address book; and a person adds a peer's address
and shows their own (ADR-0062), so a phone reaches its first peer
without an operator. Nothing else of this touches the daemon, the
transport or the wire below the chat envelope.

### Prerequisites

Stage 14's store (schema v5's `contacts`, `contact_routes`,
`conversation_index`) and chat protocol on `main`; the Android custody
seam of ADR-0042 (§20 step 6) for the Android half of ADR-0060;
**SPIKE-011 closed** before step 3, with the mechanism pinned within
ADR-0060 decision 4. ADR-0038's SPIKE-007 is not a prerequisite: the v1
desktop seals the store key at `filesystem-only` and joins the envelope
when it lands (ADR-0060 decision 3).

### Activate

No new crate. The work lands in `crates/human/chat-protocol`,
`crates/human/store`, `crates/human/app-core`, `crates/human/ui-model`
and `crates/human/ui-slint`, the two graphical clients under `apps/`, a
command-line human client under `apps/` on the same crates (ADR-0059
decision 9; the one new application of the stage, named by its
implementer), and `tools/checks/` for the manifest check of ADR-0059
decision 6.
`spikes/spike-011/` is the spike's home, under SPIKES.md's regime.

### Implement in order

1. **The card on the wire** (rust-ui-dev): `contact_card` in
   `chat-protocol` with HUMAN-CHAT.md §Contact card's bounds and
   malformed cases, the fixture cases named there, and the parser's
   rule "not a known kind is malformed". Its acceptance includes the
   three-way answer the bridge needs (ADR-0059 decision 7; rust-services-
   dev's j57): for a HumanChatV2 text the parser says NotCard, Card or
   MalformedCard(reason), where an envelope any of whose top-level kind
   copies is contact_card is a card — so a duplicate-member card is
   MalformedCard, never NotCard — and a Card carries the photo's
   decoded length as the parser measured it; the card's `identity_key`
   and `signature` (ADR-0063), the canonical bytes, the three malformed
   cases, held to the fixture vectors frozen on #343 ahead of
   the parser (`fixtures/human-chat-v2/human-chat-v2-contact-card.json`,
   with their test-only key pair), and the small-order-R and
   non-canonical-S vectors HUMAN-CHAT.md's fixture list owes to this
   step added to that file with the parser, each guarded against being
   misbuilt: the R vector shown to verify under the crate's non-strict
   `verify`, which lacks only the small-order check; the S vector
   shown to be the valid signature with S raised by the group order
   and still below 2^253, since the scalar check is in the decoding
   every verify of the crate shares, the vector failing whenever the
   verifier's `legacy_compatibility` feature is on in the build.
2. **The proposal and the acceptance** (rust-ui-dev): the identity key
   pair generated with the identity and sealed as the store key is
   (ADR-0063, ADR-0060 decision 3: its own IDK1 envelope and alias
   namespace, `<state_dir>/identity-keys/<EndpointId>.key`, the Android
   wrapping key reached through the embedded host as the store key's is,
   never the seed's custody seam); the person's own
   card in settings — one per configured endpoint, the `human` endpoint's
   in this stage (ADR-0059 decision 2 as amended, ADR-0061) — signed by
   its key; `contact_routes.identity_key`; the key-change proposal and
   the fingerprint on the identity and contact pages (ADR-0067, A 2026-10-28: `endpoint-keys/` from the Stage 22 release, and no key change from it, a different key being another identity); "Share a
   card" on one conversation sending the conversation's identity's card,
   no chooser, never automatic; the received card held as inbound content under
   RETENTION.md, shown as a proposal with the PeerId beside it and the
   same-name note; Accept writing `contacts` and `contact_routes`,
   Decline discarding; the photo decoded only after Accept with a
   memory-safe decoder at a fixed size; a local edit never overwritten,
   which the migration this step lands records — `contacts` gains
   name_source, name_at, photo_source and photo_at (STATE.md, ADR-0059
   A 2026-10-21); the sender re-encodes a chosen photo and strips every
   metadata block before it enters a card (HUMAN-CHAT.md §Contact card).
   The conversation title takes the contact's name (`human-client-ui.md`
   §4). The manifest and dependency check of ADR-0059 decision 6, with
   its self-test, lands here, and pins ADR-0060 decision 8's
   declarations too: `allowBackup="false"` and extraction rules that
   exclude every domain from `cloud-backup` and `device-transfer`
   (the retention conformance suite's item 13, unprovable there); and
   it pins the app's permission set as an allow-list (A 2026-10-22,
   ADR-0062): exactly `INTERNET`, `ACCESS_NETWORK_STATE`,
   `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_REMOTE_MESSAGING`,
   `POST_NOTIFICATIONS`, `USE_BIOMETRIC` and, from step 5, `CAMERA`
   with `<uses-feature android:name="android.hardware.camera"
   android:required="false"/>` beside it — any other permission or a
   required camera feature fails the check by name, so a permission
   enters the app only through a record that names it here; and from
   step 5 it holds the camera APIs to the Scan module alone.
3. **The encrypted store** (rust-ui-dev, after SPIKE-011): the store
   key, its versioned sealed file, the Android sealing in its own
   alias namespace apart from the seed custody under
   `background-compatible`, the desktop sealed file
   `<state_dir>/human-store.key`, the plaintext-to-encrypted rewrite at first
   open and the rollback refusal by name, the invalidated-key condition with
   discard-and-recreate offered directly, and recovery mode's confirmed
   Discard and recreate on both clients' recovery screens (ADR-0060
   decision 6), RETENTION.md's deletion property measured on the
   encrypted file, and §22's upgrade and rollback rows learning the case.
4. **Desktop and Android screens, and the command-line client**
   (rust-ui-dev): the same `ui-model` on both; every action of steps
   2 and 3 as a command, with no display (ADR-0059 decision 9) —
   **the command-line client first, ahead of the screens and ahead of
   step 2's landing for what main already holds, on the owner's word
   of 2026-10-22** ("delivering a working full fledge cli and claude
   mcp is now maximum priority", said of the software, not of how it
   is deployed — the infrastructure is not chosen yet, the owner the
   same day — so a client usable with no display and a bridge a
   Claude Code user can rely on are what is built first; the screens
   follow); `human-client-ui.md` §13 acceptance criteria for steps 2 and 3,
   proposed by rust-ui-dev and ruled by architect-cto.
5. **A peer by address, and one's own** (ADR-0062, A 2026-10-21):
   p2p-network-dev — the bootstrap-peers overlay in `profile-config`
   (loader, normalisation, the shared bound of 64, FATAL above it at
   start), the composition building the static-bootstrap provider from
   the overlay when none is authored and the provider taking adds and
   removals live, the add's class floor (ADR-0052 rule 2) in the
   method itself and the embedded host's function, the typed-only DNS
   rule at the client,
   `admin.peers.add_address`, `remove_address` and `list_addresses` and
   their schemas under one IPC minor, the embedded host's function on
   Android, `transportctl`'s add, remove and list; rust-ui-dev — the add
   screen (typed or scanned) and the show screen (text and QR) on both
   clients and the command-line forms, the QR encoder and decoder on the
   licence allow-list or with their ADR, the ui-model's address list;
   ux-designer — the two flows under `design/`, onboarding's third step
   first; §13 criteria proposed by rust-ui-dev and ruled by architect-cto.

### Exit gate

(a) Steps 1–5 landed with their tests green on `main`; (b) the
conformance cases, by name: a valid card accepted creates the contact
and names the conversation; a card from an unknown kind or over a bound
is rejected locally with no network effect; a card over broadcast is
ignored; a second card from the same route is a new proposal and
overwrites no local edit; two same-name cards from two PeerIds are two
proposals; a declined card leaves nothing in the store; a photo chosen
with a GPS block and a camera serial leaves the sender with neither; an
accepted card never overwrites a locally edited name or photo, and the
contact page says where each came from; a card accepted on a second
route of a known PeerId creates a second contact and the proposal names
the contact sharing its node, and a contact never holds two routes of one
PeerId (ADR-0061 decision 4, A 2026-10-21 (ii)); the card shared to two
conversations is the conversation's identity's each time and nothing
sent names another identity (the two-identity case is §30's gate); a
card's signature verifies at the receiver and a card replayed from
another PeerId is malformed; a card with a changed identity key on a
known route is shown as a key change and accepted only by the person; (until the Stage 22 release; from it, ADR-0067 decision 5: another identity)
the identity key never enters the store, a log, IPC or a backup; a confirmed discard during a stalled rewrite
removing the plaintext and keeping the key and the complete copy,
which the next open promotes, the screen listing the plaintext alone;
the same discard with the copy unopenable (no key, an invalidated
key, a key that does not open it, a damaged copy) removing the
plaintext, the copy and the key in one step, the screen listing the
full loss, and no second screen; the command-line discard refused
without its confirmation flag; every action
of steps 2 and 3 driven from the command-line client in a shell with
no display; the photo is not
decoded before Accept; no contacts permission, no contacts library,
`allowBackup="false"` and total extraction rules in the Android build,
and the permission allow-list of step 2 (the tree check, broken on
purpose once per declaration and once per allow-list failure: an extra
permission, and the camera feature declared required); the
store file, its log and its journal contain no plaintext of a contact
name, a route or a retained message after a clean close and after an
unclean one; a store whose key is missing opens nothing, reaches recovery mode
with the confirmed Discard and recreate, and that action leaves the
identity and trust untouched; an invalidated key (Android) is offered
discard-and-recreate directly; the plaintext-to-encrypted rewrite killed at each step
(after the export, after the mark, during the scrub, after the
unlinks) loses no row on the next open, and a plaintext store with a
damaged header reaches recovery mode, not discard; (c) SPIKE-011's Result cited with its figures; (d) the
owner's privacy review of Stage 15's carry 11 answered in the record —
over the card (what it still discloses: ADR-0059, Security
implications) and over `read_pairs`, `conversation_index`,
`contact_routes.last_seen` and the contacts' provenance columns, which
STATE.md puts in the same review; (e) step 5's cases, by name: an
address added on the phone for a trusted peer is dialled and survives a
restart, with no static-bootstrap entry authored; on Android the camera
permission is asked at the first Scan and at no other moment, and a
refusal leaves the Scan screen offering typing (ADR-0062 decision 8,
A 2026-10-22; device rows: an instrumented test or a dated device-run
record, as §20 (b) defines them), and no camera use exists outside the
Scan screen (the tree check of step 2: the camera APIs referenced from
the Scan module and nowhere else in `apps/human-android`, broken on
purpose once); the no-reach notice shows with the overlay empty and the
trust set empty, and one overlay entry or one trusted peer hides it
(ADR-0062 decision 8, A 2026-10-22; a ui-model test); a string outside the
grammar is refused by name and nothing is stored; the 65th entry is
refused, and a profile whose authored and added entries exceed 64 fails
to start naming the overlay; every special-use class of ADR-0052 rule 2
is refused by the method itself, `transportctl` as the caller, and a
private-range address is admitted; an add under an authored
`enabled: false` provider is refused by name, and overlay entries
already present under one raise the load-time diagnostic and list as
not dialled; a DNS
name is admitted typed and refused from a scan; a scanned QR made by a
hostile party adds its addresses and nothing else, the trust set
unchanged, and one refused line refuses the whole scan; the shown QR
decodes to this node's addresses and PeerId and nothing else, none of a
refused class; a removed address is dialled no more without a restart,
and an authored one cannot be removed; `transportctl` lists what the
app added; two phones on one LAN, each fresh, connect after each has
scanned the other and trusted the shown PeerId, and not before —
"connect" being a connection the data plane admits on which a
message crosses (A 2026-10-24): a TCP and Noise handshake that the
untrusted side ends at establishment is the refusal itself by design,
since a peer is classed only once Noise has authenticated it
(`architecture/transport/libp2p/SECURITY.md`); what the run file
`tests/android-e2e/runs/2026-10-24-pixel-9a-a40-wifi-fresh-pair.md`
(#417) measured is that with one side trusting nothing crossed in
either direction, the dialler's row reading `denied` in five runs and
`connected` in one, the close itself unquoted there.

### Record

The owner's word closes it, as every stage. The `Met.` block names the
cases, SPIKE-011's figures, the privacy review's answer and what was
carried.

**Met (2026-10-25; the closing record).** Stage 21 closed on the owner's
word of 2026-10-25 — given on the arming of the pull request that lands
this record, which is its approval on record, as §28's was; the
direction was the owner's "complete stage 21" of 2026-10-24 — having
run beside Stages 17, 18 and 19 from 2026-10-21, on the steps above in
order, each in its lane's pull requests, the stage's five decisions
(ADR-0059, ADR-0060, ADR-0061, ADR-0062, ADR-0063) all Accepted before
the close, ADR-0064 (the end-to-end layer above them) Proposed and not
this stage's: step 1, the card on the wire (rust-ui-dev:
the parser and its three-way answer, the fixture vectors frozen on #343
ahead of it, the identity key and signature of ADR-0063 on #344); step
2, the proposal and the acceptance (the manifest and dependency check,
the identity key pair and its sealed file, the proposal and contact
screens #407, the Android key under the Keystore #414, the unusable key
and Make a new key #423, Undo and the swipes #433, the same-name key
#437, the permission allow-list #436); step 3, the encrypted store
(#377, after SPIKE-011 #342); step 4, the command-line client first
(#368, #369, #387, #429: every action of steps 2 and 3 as a command,
ADR-0059 decision 9 met on the owner's word of 2026-10-22) and the
screens on both clients (#384 the add page and the no-reach notice,
#407, #409 Show my address and the desktop's scan of an image, #418
Scan a code with the phone's camera, #428 the superseded address);
step 5, a peer by address and one's own (p2p-network-dev: the overlay,
the provider, the admin methods and `transportctl`'s verbs; rust-ui-dev:
the add, Show and Scan screens, the camera module `CodeCamera.kt`;
ux-designer: the two flows in `design/2026-10-22-add-a-peer.md`, #405).
The exit gate: (a) steps 1–5 are on `main` with CI green at the merge
of the last gate item (#436, 08ad14be); (b) each case by a named test
at the lowest layer that proves it — the store's in
`crates/human/store/tests/` (`contacts.rs`, `at_rest.rs`,
`released_content_encrypted.rs`), the wire's in
`crates/human/chat-protocol/tests/`, the application's in
`crates/human/app-core/tests/` (`cards.rs`, `card_photo.rs`), the
facade's in `crates/human/transport-client/tests/facade.rs`, the
models' and the views' in `crates/human/ui-model/tests/` and
`crates/human/ui-slint/tests/`, the Android platform's in
`crates/human/android-platform/tests/service.rs`, the command line's
beside its source under `apps/human-cli/src/`, and the two clients' end
to end in `tests/desktop-e2e/tests/human_cli.rs` and `human_app/`:
the valid card by
`a_valid_card_accepted_creates_the_contact_and_names_the_conversation`;
the unknown kind or over-bound card by
`a_card_of_an_unknown_kind_or_over_a_bound_is_rejected_with_no_network_effect`
(the facade's, watching both endpoints and the room, with a control
that the watch sees traffic); broadcast by
`a_card_received_over_broadcast_is_ignored_and_shows_nothing`; the
second card from one route by
`a_second_card_from_the_same_route_updates_it_and_overwrites_no_local_edit`
and `a_later_card_names_the_values_it_changes_and_the_edit_it_keeps`;
two same-name cards by
`two_same_name_cards_from_two_peer_ids_are_two_proposals` (and the
Cyrillic lookalike as the same name by the store's key,
`a_lookalike_name_on_another_peer_id_is_named_as_the_same_name`); the
declined card by `a_declined_card_leaves_nothing_in_the_store` and the
command line's `decline_writes_nothing`; the photo's metadata by
`a_photo_chosen_with_a_gps_block_and_a_camera_serial_leaves_the_sender_with_neither`;
the local edit and its provenance by
`an_accepted_photo_is_kept_as_bytes_and_a_photo_the_person_set_is_never_replaced`
and the page's
`the_contact_page_says_where_each_value_came_from_and_a_local_edit_stands`;
the second route of a known PeerId by
`a_card_on_another_route_of_a_known_peer_id_makes_its_own_contact_and_names_the_one_sharing_its_node`;
the card shared to two conversations by
`the_card_shared_to_two_conversations_is_the_conversations_identitys_each_time`
over two daemons with a tap on the sender's IPC; the signature by
`a_built_card_verifies_on_its_route_and_on_no_other`, the frozen
vectors' `every_frozen_card_gets_its_verdict_and_its_one_reason` and
the replay by `a_malformed_card_is_counted_as_a_card_and_never_stored`;
the key change by
`a_changed_key_is_a_key_change_and_accepting_it_replaces_the_key_on_that_route_alone`
and `a_key_change_is_accepted_only_by_the_flag_named_for_it` (neither
is in the tree since ADR-0067 decision 5 withdrew the key change: the
second went 2026-11-22 with the flag, `0d9f5eaf3`, the first
2026-12-02 with the flow, §30's note of 2026-11-24); the
identity key out of the store by `the_identity_key_never_enters_the_store`
(raw, base64 and hex, with a control) and out of the logs, IPC and
output by
`a_photo_set_from_a_file_reaches_the_contact_and_the_key_stays_in_its_file`,
out of a backup by the manifest check alone (`allowBackup="false"` and
every domain excluded, so no file of the app is backed up — no case
reads a backup); the stalled rewrite's discard by
`a_discard_during_a_stalled_rewrite_removes_the_plaintext_and_keeps_the_key_and_the_copy`
with the screen's `the_partial_confirmation_names_the_unfinished_file_only`;
the unopenable copy's by
`a_discard_with_the_copy_unopenable_removes_plaintext_copy_and_key_in_one_step`
(all four spoilings) with
`the_full_confirmation_lists_every_loss_and_cancel_has_focus`; the
command-line discard by
`a_discard_is_refused_without_the_scope_it_lists_and_removes_nothing`
and `a_store_without_its_key_is_discarded_only_on_its_confirmed_scope`;
every action of steps 2 and 3 from a shell with no display by the
`human_cli.rs` cases run under a cleared environment
(`a_card_shared_accepted_edited_and_deleted_across_two_daemons`,
`a_key_change_is_made_and_accepted_only_on_its_flags_across_two_daemons`
— since 2026-11-24, `5a56206bc`,
`a_first_card_is_accepted_the_only_route_is_kept_and_a_damaged_key_file_is_shown`,
its key-change half cut —
the photo case and the discard case above) over the verbs ADR-0059
decision 9 names, complete with #429; the photo not decoded before
Accept by
`a_photo_reaches_the_screens_decoded_only_once_it_is_accepted_with_its_time`
and the decoder's bounds in `card_photo.rs`; the Android build's
declarations and the permission allow-list by
`check_android_contacts_and_backup.py`, its self-test breaking it once
per declaration and once per allow-list failure (`allow-list-extra`,
`camera-required`; #436); no plaintext at rest by
`a_new_store_is_encrypted_from_its_first_page_under_a_new_key` after a
clean close (a contact, its peer and the messages filled, the store
dropped, the files searched for each and for the SQLite header) and by
`no_plaintext_after_an_unclean_close_of_the_encrypted_store` after an
unclean one (the content in the write-ahead log, a control asserting
it), with the deletion property's
`released_content_is_absent_from_every_decrypted_page_after_a_clean_close`;
the missing key by
`a_store_whose_key_is_lost_is_discarded_and_recreated_on_the_persons_word`
on the shipped window (identity, key, profile and trust compared before
and after); the invalidated key by
`an_invalidated_store_key_refuses_the_start_and_discard_recreates_the_store`
against a fake Keystore; the rewrite killed at each step by
`the_rewrite_killed_after_each_step_loses_no_row_at_the_next_open`
(eight crash points) and the damaged header by
`a_plaintext_store_with_a_damaged_header_reaches_recovery_mode_not_discard`;
(c) SPIKE-011's Result (SPIKES.md, 2026-10-21): PASS for the first
candidate, SQLCipher 4.14.0 as `rusqlite`'s
`bundled-sqlcipher-vendored-openssl` builds it, within ADR-0060
decision 4's criterion of twice the plaintext baseline on both targets,
judged on medians — on the desktop every operation within x1.21 of the
plaintext at 500 and 2000 kept, at schema v7 and v8, no single round
above x1.93, a cold open of 5–8 ms; on the Pixel 9a every operation
within x1.58 at 500 and 2000 kept at v7 and v8, two rounds of 36 above
x2 at v7 and none above x1.85 at v8, a cold open of 42–54 ms against
the one-second bound (that it read from the medium rests on
`posix_fadvise(DONTNEED)`, not measured on f2fs), the deletion property
holding on the device's encrypted file; and the walk was quadratic whatever the engine, 23.8 s
on the desktop and 10.8 s on the device at the 20 000-row stress row
under SQLCipher, 146 ms and 127 ms once schema v8 indexed
`(received_at, row_id)` on both inbound tables — the stage's one store
schema change the spike itself caused; (d) the owner's privacy review
of Stage 15's carry 11, answered here — the answer architect-cto's
reading, the owner's by the word that lands this record, as every
ruling of this stage: over the card, what it still discloses is what
ADR-0059's Security implications state and nothing more — a person's
name and face, sent to one peer on the person's own action and never
to the trust set (decision 2), bound to the node's PeerId, so that any
two holders of the node's cards who compare link every identity of the
node (a person who needs identities that cannot be linked needs
separate profiles, ADR-0061 decision 5), the impersonation of a known
name made visible by the PeerId beside every proposal and the same-name
note rather than prevented, the photo decoded only after Accept, and no
address book read, by the manifest check; over the store's content-free
columns, each named for what it holds: `read_pairs`, where a message
came from, the id its sender gave it and when the pair was written, at
most 4096 rows and no text; `conversation_index`, whom a conversation is with (a peer and its endpoint, or a channel), which identity it speaks as (`local_endpoint_id`, Stage 22's column, STATE.md A 2026-10-25; every row is the `human` identity's until then), its title — the contact's display name, which the contact
row holds already, or one the person set, a name they chose; the one
column of the set that holds a name, and one no code writes today, so
a writer of it falls under the rule below — when it was last active
and when its card was last shared;
`contact_routes.last_seen`, when a route last reached — a column no code writes today, NULL until a writer is decided (`schema.rs`), under the rule below like the title; and the
contacts' `name_source`, `name_at`, `photo_source` and `photo_at`,
whether a name or a photo came from a card or from the person, and
when. None of them leaves the device: none is on the wire, none is in a
backup (`allowBackup="false"`, every domain excluded), and all are
ciphertext at rest under the platform-sealed key since step 3; what
each discloses, to whoever holds the open store, is when and with whom
the person talked, which the conversation list shows in any case. The
review accepts every one as it stands, the title included on both of
its readings, with one rule: no column of
this set, and no derivative of one, reaches the wire, a backup, a log
or an export without a record that names it; (e) the added address by
`an_added_address_is_dialled_and_survives_a_restart_with_no_provider_authored`
(`crates/transport/composition/tests/bootstrap_overlay.rs`) and on the
phones below; the camera permission's timing by the dated device-run
record `apps/human-android/device-runs/2026-10-25-samsung-a40-camera.md`
(#436: on the A40 at API 30, CAMERA asked at the first press of Scan a
code and at no other moment of a launch, the add page and a restart;
Don't allow leaving the add page with its field, its line and typing)
and a refusal leaving typing by
`a_refused_camera_returns_to_the_field_with_its_line` and
`a_camera_refused_for_good_offers_open_settings`; no camera use outside
Scan by the same check's `camera-api-*` cases (`CodeCamera.kt` the one
module, `MainActivity.kt` allowed the ask alone; #436); the no-reach
notice by `the_no_reach_notice_shows_on_two_empty_lists_and_nothing_else`;
the grammar by `each_refusal_is_named_and_writes_nothing`, which is also
the 65th entry's, and the start failure by
`a_composed_count_past_64_stops_the_start_naming_the_overlay`; the
special-use classes by
`transportctl_adds_lists_and_removes_and_the_method_refuses_every_special_use_class`
(fourteen classes against a live daemon, a private address of each
family admitted) and the floor's unit test
`the_add_floor_refuses_every_special_use_class_and_admits_private_and_public`;
the disabled provider by
`a_disabled_provider_refuses_the_add_and_lists_the_overlay_as_not_dialled`;
the DNS name by `a_scan_is_taken_whole_or_refused_whole_before_it_is_sent`;
the hostile code by
`a_hostile_code_scanned_adds_its_addresses_and_nothing_else_the_trust_set_unchanged`
(through the facade to a real daemon, the admin socket watched; #436)
with `the_host_adds_a_scan_all_or_none_through_its_binding` for the
whole-or-none rule; the shown code by
`show_draws_a_code_that_reads_back_as_its_lines` and
`the_shown_code_reads_back_as_this_nodes_own_addresses_and_peer_id_alone`
from the shipped window's pixels (#436); the removal by
`a_removed_address_is_dialled_no_more_without_a_restart` and
`an_authored_address_cannot_be_removed_and_an_added_one_leaves_at_once`;
the listing by the same `transportctl` case and the command line's
`a_peer_added_by_address_is_listed_refused_by_class_and_removed`; and
the two phone rows: an address added on the Pixel 9a for the A40
dialled and surviving a restart, 4 of 4 at 96c2a52b
(`tests/android-e2e/runs/2026-10-24-pixel-9a-a40-wifi-added-address.md`,
#417: runs 5–8; runs 2 and 4 before it failed on the cases' design,
1 and 3 were not run), its cache-on variants' 12 runs passed with the
three "neither" runs no control (`…-cache-on.md`, #421) and then 12 of
12 again at 8f978966 with the control live, B listening through A's
15 s window and A unconnected at every poll
(`…-cache-on-control.md`, #448), and the reboot, with the peer cache off, in its second run, 193.86 s, the first stopped at the harness's 1200 s wait for the phone's new address (`…-cache-on.md`, `…-reboot.md`, #421); two
fresh phones on one LAN connecting after each trusted the other's
PeerId and not before, 3 of 3 at cc64aa55 (`…-fresh-pair.md`, #417:
5 of 6 across the file, run 2 failing on the case's design), "connect"
read
as an admitted connection carrying a message (A 2026-10-24). The
status value does not move: Stage 18 stays the lowest open stage.

**Measured, and carried as limits.** Carried by name, each to its
owner:
- The two phone rows added the address through the binding's add, the
  call the Scan screen makes, not by scanning a shown code: the Scan
  screen landed after them (#409 the image, #418 the camera). Row 2
  through the real Scan is p2p-network-dev-02's (j69), on the owner's
  word to clear both phones; its run file is that carry's evidence
  when it runs, never a condition of this close.
  Note, 2026-11-10: it ran and passed. One run, 175.57 s, on the
  Pixel 9a (API 37) and the A40 (API 30) over Wi-Fi, both cleared, the
  app at d1be8eb89: each phone was added on the other's Add page by
  scanning the code the other showed, a person holding the camera, no
  address given through the binding; no message crossed with neither
  trusting or with A alone trusting, and one crossed each way once
  both trusted
  (`tests/android-e2e/runs/2026-11-10-pixel-9a-a40-wifi-fresh-pair-through-scan.md`,
  #608). The file names what it does not prove: one code each way and
  one run, which address each scan added (the peer cache was on), and
  the one-sided step with B trusting first; a code the camera cannot
  read, or a damaged one, was not tried; the try counts in each
  closed window were printed and not asserted, so a window of one try
  would pass; and the address was never withheld, so the run does not
  show that one is needed. Carried beside it, to
  p2p-network-dev-02, by architect-cto's word in this note: the Add
  page's address field is not this row's route (architect-cto's
  ruling of 2026-11-09, REPLY 01a1bfb4, as the run file cites it), two
  runs through it on 2026-11-09 having failed in step 1,
  one of them on the capitals a key event loses (§20's record after
  Stage 17's close, the same file's note); and the driver's handling
  of an add answered other than `added` (#622) ran against a stand-in
  adb on the host, on no device.
- The cache-on control measured nothing else dialling B after the
  restart for the shipped profile with Kademlia off; with Kademlia on,
  the cache's write timing for a kill sooner after a connection, and
  who dialled beyond inference stay unproved (`…-cache-on-control.md`
  names each): p2p-network-dev-02's (j69). Row 2's run through Scan
  (the note above, 2026-11-10) restarted nothing and measured none of
  the three; they stay carried.
- What the phone rows share, as their files list it: every case ran by
  the app's instrumentation in a fresh process, no window shown and
  the network service not started (`…-fresh-pair.md`; `E2eCase.kt`
  starts no Activity and no service); every file names a relayed
  path, the app in the background, IPv6 and a LAN that isolates its
  clients as not run; row 1's file adds DCUtR and AutoNAT and dozing;
  it and its cache-on variants add a change of network and the app's
  graceful stop (their restart is the platform's force-stop) and, with
  the reboot row,
  assert the connection only, never a message (`…-added-address.md`,
  `…-cache-on.md`, `…-cache-on-control.md`, `…-reboot.md`); the reboot
  row ran with the cache off, so a reboot with the cache on is not
  proved (`…-reboot.md`), and the fresh-pair row's B-side close wait is
  the case's code, exercised by no run and checked by no test
  (`…-fresh-pair.md`). p2p-network-dev-02's, carried here until a
  Stage 18 matrix row names one.
- The camera row's record does not show a second press of Scan a code
  after a refusal (where a lasting refusal names Settings), a grant and
  a real scan (#418's device check), a phone without a camera, TalkBack's
  reading, or the Pixel's API 37 (the record names each): rust-ui-dev's,
  the next camera device record.
- The same-name rule: design 5.4.1 (#438) decides one name by three
  keys (case, shape, compatibility shape; any match), the store's
  `name_key` computes the case key alone and the ui-model's titles
  compare exactly; `human-client-ui.md` §13 bullets 4 and 9 state the
  three-key rule (A 2026-10-25), the store and the titles are
  rust-ui-dev-02's gap (j60 and after). Closed by #522 (2026-10-31,
  j60): the keys are `crates/human/core` `names.rs`, schema v12 holds
  all three beside the name, the standing and the titles ask the one
  rule (STATE.md's v12 paragraph; TM-56 names the tests).
- `contact_routes.local_endpoint_id`, the composite key and the
  backfill are Stage 22's (STATE.md, A 2026-10-25; plan §30 Activate,
  rust-ui-dev's with the store); every row is the one `human`
  identity's.
- Acceptance 10's superseded cases need a hold-the-call hook
  (rust-ui-dev-01's j157); #428 covers the read-back. Closed by #695
  (2026-11-16, j284) for eleven of them, run against a real daemon in
  `tests/desktop-e2e/tests/human_app/superseded.rs`, the hook the test
  crate's. Not run against a daemon then: the five kinds the design
  note's §5.7 named (`design/2026-10-22-add-a-peer.md`), held by
  `ui-model`'s and `ui-slint`'s `tests/peers.rs`. #707 (2026-11-17,
  rust-ui-dev-02's j121) runs five more cases in that file against
  real daemons, sixteen in all, each asserting focus: a superseded add
  carrying an earlier `AddUnknown`'s line (read back failing and
  succeeding), Trust again after `TrustStepSupersededUnread` writing
  nothing (`TrustUnavailable`, the daemon stopped), and a
  superseded-unread Trust decided by a later read (trusted and not
  trusted). Still not run against a daemon, by the note's §5.7: that
  Trust again answered `Internal` (`TrustFailed`; the app reads the
  daemon's `Internal` as unconfirmed, so only an invented answer
  gives it), and the announcement and the no-action snackbars' time
  (the view's; that client has none). Neither the window nor Android
  was run for these cases.
- The allow-list reads the source manifests; a permission a library's
  manifest merges in is visible only in the merged manifest (#436):
  rust-ui-dev's, the check's authors, with devex-tooling for its
  wiring. Closed by #694 (2026-11-16, rust-ui-dev-02's j116): the build
  reads the merged manifest of the debug and of the release variant
  (`verifyDebugMergedPermissions`, `verifyReleaseMergedPermissions`,
  `app/build.gradle.kts`) and fails the APK's packaging, which an
  assemble and an install both reach (`package<Variant>`, from
  606fa202c; the assemble alone before it, which `installDebug` does
  not go through), on a `<uses-permission>` or
  `<uses-permission-sdk-23>` that `app/permissions.allow` does not
  name, or on a `<permission>` defined; the tree check fails when that
  file and its own allow-list differ or the file is absent. The list is
  the seven permissions main's merged manifests held at 8d8165e8d, the
  source manifest's own, no library merging one in. Both tasks ran in
  the PR's `android apk (assembleDebug)` job at 311b0cb95 and passed.
  The refusal has two records. From 606fa202c each variant task
  depends on `verifyMergedPermissionsRefusal`, which holds the same
  judgement to manifests planted for it wherever a variant task runs,
  that CI job included: an unlisted `<uses-permission>`, an unlisted
  `<uses-permission-sdk-23>`, a `<permission>` and an empty list must
  each fail, and a listed one pass. A variant task failing on a
  permission a real library merged in was shown on the author's host
  with a throwaway library module and a release-only manifest (the
  PR's record); no CI run has seen that. Not checked: the
  instrumentation APK's merged manifest; an app bundle's manifest,
  which a bundle merges for itself (the project builds none);
  `<uses-feature>`, `<permission-tree>` and `<permission-group>` in a
  merged manifest. The CI wiring needed no change, both assembles
  being CI's and the release run's already.
- The hostile-code case does not drive a window's scan: Open an image…
  is the portal's dialog, so the code reaches the facade through the
  binding the scan controls call (#436): rust-ui-dev's, if a window's
  scan is ever driven.
- No boot start of the app by product rule, so "survives a reboot" is
  the app started again after the reboot — by the test's
  instrumentation; a start from the launcher was not run
  (`…-reboot.md`). Not owed: the product rule.
- The two-identity card case is §30's gate, rust-ui-dev's; A's claude
  identity is unkeyed (#437's desktop-e2e limit).
- The no-reach notice: a ui-model test only; not on a device —
  rust-ui-dev-01's, with the next device record.
- One's own card row (design 5.5): a shared card is pending outbound
  under RETENTION.md and reaches Accepted, Not sent or Cancel like any
  sent message, but at the close the client showed it no row —
  `listing::list_all` decoded a pending row only as a message, the
  model held no item for a card row, so Retry and Cancel were never
  offered on a Not sent card and item 13's withdrawal removed a row
  nobody saw (rust-ui-dev-02, 2026-10-27, QUESTION 01a17ade; the
  ui-slint README named it on their branch). Not named by this gate,
  which proves the card's sending and acceptance and not the sender's
  view of it; carried to rust-ui-dev-02 as j54's next batch, with
  `CardSentLabel`, the status line and kind C swipes as 5.5 specifies.
  Built on their `feat/j54-own-card-row` branch (2026-10-27, #471): the queued card as its row, a pending card read back
  after a restart from its stored payload by a reader that skips the
  signature step for the sender's own rows alone (HUMAN-CHAT.md
  §Contact card, A 2026-10-27, since the node's PeerId is unknown
  before a session), Retry and Cancel with no Show source, no menu
  once Accepted, the list's preview and the command-line client's
  additive `card` member; `CardSentLabel` and `CardSentPhoto` carry
  language-culture-en's final words (2264bba7, the same branch),
  not placeholders. Still not built: the
  "may have left" record (the next bullet) and the share date of a
  card Accepted after a restart.
- The silent first key's third record (ADR-0063 decision 1, A
  2026-10-27): a conversation's record that a card of the identity may
  have left this device, kept through a cancel after an attempt that
  may have reached the remote (`Cancelled { may_have_reached: true }`).
  The share record and the pending rows are read at #467; this record
  is a store change and is not: a card cancelled after such an attempt,
  then the key file lost, still gets a silent key, and its conversation
  is not in Make a new key's share-again list, which `new_key_start`
  builds from the shares recorded, the own-card rows pending and the
  shares owed (#467's named limit, rust-ui-dev-02's QUESTION 01a17afd).
  Design 5.3 and section 7 name the record as the design, as a design
  note does; this bullet, not the note, is where its not being built
  is said. rust-ui-dev-02's, the batch after 5.5's or with it.
  Ruled 2026-10-31 (rust-ui-dev-02's QUESTION 01a19121, DECISION
  01a19125-9eb5): not built before Stage 22. ADR-0067 (A 2026-10-28)
  withdrew the silent first key — a missing key is always the
  key-missing state — and the key change, so this record's first reader
  is decided gone and its second, Make a new key's share-again list,
  becomes the replacement identity's list over the old EndpointId's
  conversations; a schema step and a migration for a predicate the
  Stage 22 release deletes are not taken, and ADR-0067 builds nothing
  before Stage 22 opens on the owner's word. The same ruling covers the
  share date of a card Accepted after a restart in its one unbuilt case
  (#467 R5: an old-key own-card row still Sending when Make a new key
  ran, then a restart, then Accepted, which the facade records as the
  new key's share): under §30 step 2 that row's conversation is the old
  identity's by its `local_endpoint_id`, and no per-row key epoch is
  needed. Until that release the gap stays open with no installed base
  (the owner's word in ADR-0067); on this build its failure is a
  key-change proposal shown at the counterparty, not a silent one. Both
  are step 2's items in §30.
- Found after the close, from the owner's review of the client
  (2026-10-27, judged by the review class at f2295901), two of step
  2's card photo: the picked photo's read had no deadline or cancel,
  and a late pick replaced a newer one — fixed on #483 (378bedde
  opens and reads the photo for its request under a cancellation
  signal within one 30 s deadline and a bound of three read workers,
  41f99f82 and 9044e244 its wait; ba2d0153 and 447ecf7d take a pick
  only as the answer to the editor's latest request, unique in the
  process), host-tested; run on the Samsung A40 on 2026-11-03
  (`apps/human-android/device-runs/2026-11-03-samsung-a40.md`, build 79d72395,
  whose tree carries #483): the device's own provider answered the
  `ACTION_GET_CONTENT` request with no chooser, a cancel left the card
  unchanged, a chosen file was shown, saved and kept across a cold
  restart; TalkBack stays unexercised.
- The start listing, from the same review (P2-1): `list_all` decoded
  every pending, unread, kept and card row and every contact into one
  Update, and card standing was O(K × C), so a trusted peer's unread
  backlog could exhaust memory at start. Ruled 2026-10-27 (rust-ui-dev-
  02's QUESTION 01a17bcc): a bounded window handed to the model, the
  rest in the store and fetched as the model has room, with a
  content-free "more remain" count — consistent with RETENTION.md,
  whose read state begins at presentation, under four constraints: the
  badge and the arrival notice count every decodable unread row, in
  or beyond the window; retries read the store, never the window; an
  unshown proposal survives process exit; Keep, Dismiss, Cancel and
  Undo keep their rules in the window. The design is
  `design/2026-10-27-start-window.md` (#472). Built in two batches
  by rust-ui-dev-02 after #483: first the store's schema v10 (#489:
  a name key beside each contact, a content-free kind on the inbound
  rows, the covering indexes for the start's counts, each versioned
  and recomputed at open; STATE.md's rows and HUMAN-CHAT.md's text
  are architect-cto's on it), which changes nothing a person sees;
  then the window itself, and with it the check for the rule that the
  distinct endpoints the store holds per PeerId — conversations
  indexed and routes under contacts — are at most the contract's 64
  per profile, a 65th discarded and counted as a malformed envelope
  (HUMAN-CHAT.md, STATE.md; ruled 2026-10-27 to ux-designer-01 and
  rust-ui-dev-02). The check was built by the second batch's first
  PR (#492: a4fe14f0 indexes every direct conversation with its first
  row and counts a peer's endpoints, ab853729 refuses the 65th source
  endpoint inbound and on send), in the transport client's commit and
  send paths. Of the window itself, main holds the store's reads — a
  conversation read between two bounds within an unread room
  (a3141a83, #492), the cursor rebuilt from a row's time, keep and id
  (eec75cd5, #498) — and, in the model, Chats drawn from the store's
  summaries in a windowed mode beside the listed one (3d26f9be,
  #498), which no view selected until #515; the test #483 holds for its
  constraint (b), a pending row that does not decode resent after a
  restart (b046573a). The model's window — the protocol layer that
  makes the windowed mode what the person sees — landed in that
  batch's four last PRs (rust-ui-dev-02, 2026-10-30 to 2026-10-31):
  #515, the desktop's window with its failure paths under test and the
  fixes they found; #517, Android on the windowed start, the desktop's
  AT-SPI window cases, and the run on the Pixel 9a and the Samsung A40
  (`apps/human-android/device-runs/2026-10-30-windowed-start.md`);
  #519, the command line started windowed, `messages` and `read`
  walking a conversation oldest first in two passes through the
  model's own commands, the first pass printing nothing and marking
  nothing read and a row committed mid-walk printed after the walk's
  last row (architect-cto's conditions, REPLY 01a18d00; `status` and
  `conversations` count the store's unread rows, cards included, the
  undisplayable rows apart); and #520, `list_all`, `Listing` and
  `Update::Listed` removed, so no client lists the store at start.
  Closed 2026-10-31: the window as seen is the build's. The walk's cost
  on a backlog of tens of thousands of rows, left open by name at the
  close as not measured on the window's read, was measured on
  2026-11-04 (#556, rust-ui-dev-01,
  `crates/human/app-core/tests/window_cost.rs`; SPIKE-011's entry,
  A 2026-11-04): at 20 000 unread rows of 512 bytes in one
  conversation, release, one desktop run, the start 31.9 ms and
  0.02 MiB of Rust heap beside 3.53 MiB of SQLite's, the first page
  2.4 ms and 0.23 + 0.02 MiB, the walk 34.8 ms and 3.14 + 0.02 MiB
  over 16 pages, ending at the model's 1024 held rows with the oldest
  not reached, so the held-row ceiling and not the backlog bounds what
  a conversation pages in; the case in CI holds the start's and the
  first page's Rust peak, and the first page's SQLite peak, at 2000
  rows within one page's slack of 200's. Left open by name at that
  close, and closed on 2026-11-04 on the A40
  (`apps/human-android/device-runs/2026-11-04-samsung-a40.md`, #560): the
  Android chat case rerun on a phone after the removal, both device
  cases passing three times on a build carrying #520; and the A40's
  pane, left on "Select a conversation" 3 s after a tap in the first
  record, re-measured by the phone's own clock on a debug build (the
  cargo dev profile, unoptimised): the page switched 0.49 s after the
  Enter on the one open traced, and the UI thread stayed busy 12.3 s
  and 7.7 s on the two opens measured before it took the next input;
  two opens, one host-timed and the 12.3 s one, ended in an ANR with
  `android_main` at 11.6 and 11.7 s of CPU, and the 7.7 s one raised
  none, so the cost is the first draw after a page and not the
  network; on an optimised library (the debug APK with its native
  library built `--release`, a local change on ed46059f's tree) the
  same kind of open, the conversation whose one long message draws some
  900 lines, took 1.41 s against a 1.22 s control with no dialog, so
  the stalls and the ANRs are the unoptimised library's (rust-ui-dev-02's
  j90, the record's own section). Still open: the pane on a release
  APK, which was not installed; a body much longer than the chat case's
  on the phone (a desktop body past the renderer's height panics it,
  TM-57, j92); and a reply whose target lies beyond the held rows read
  as `unavailable` on the command line, the store lookup by message id
  architect-cto's to decide (j462). (A 2026-11-13 — the second of the
  three closed: as this entry was written, a desktop body past the
  renderer's height panicked it. Since #565, merged 2026-11-06, a body
  past 2,000 grapheme clusters or 40 lines is drawn in the conversation
  as its preview and whole only in the reader; since #583, merged
  2026-11-07, a piece is split by its measured extent, so no drawn item
  passes the 8,000-pixel item extent (`HUMAN-CHAT.md`, Bounds); and
  since #652 TM-57's row names the tests,
  the long shapes opened on the A40 among them
  (`apps/human-android/device-runs/2026-11-12-samsung-a40-release-profile.md`,
  a debug APK with its library at the release profile); what that row
  leaves unproved is in its limit cell. The pane on a release APK and
  the reply's target stay as written.) (A 2026-11-14 — the third was
  closed too, and the note of 2026-11-13 was wrong to leave it "as
  written": the lookup was decided and built before that note. As
  this entry was written, a reply whose target lay beyond the held
  rows read as `unavailable` on the command line. #535, merged
  2026-11-03, built the lookup of `design/2026-10-27-start-window.md`
  §5.2: schema v13 answers from two indexes whether the conversation
  holds the target, unread or kept, and never reads a row; such a
  reply prints `{"stored": true}` on the command line
  (`apps/human-cli/README.md`; `a_reply_to_a_stored_target_prints_stored`
  in `apps/human-cli/src/output.rs`) and draws "In reply to an earlier
  message" in the conversation. `{"unavailable": true}` stayed for a
  target the store does not hold in that conversation, and for the
  other cases that README lists. Of the three, the pane on a release
  APK stays as written.)
- Found after the close, from the owner's second review of the client
  (2026-10-27, judged by the review class at 1b37e0ef), three of this
  stage's, each P3 and none reaching a screen in a way the review
  class found wrong today. The store's channel badge
  (`unread_counts`, #489) counted distinct application ids per
  channel, merging two publishers' reuse of one id that the page and
  the model show as two items: architect-cto's STATE.md sentence said
  so and was corrected (A 2026-10-27 (ii), rows of a decodable kind,
  one per row); the query and its test changed with it on #492
  (62d11cb5), before any screen read the count. `interweave-human send … -` reads stdin whole with
  no ceiling before the session opens, and `listen --input` reads
  lines with no line ceiling into an unbounded channel and an
  unbounded waiting queue, so a pipeline can grow the process without
  reaching the chat's bounded encoding — a local exhaustion, not a
  network one: bounded as the same crate bounds `peers add -` and
  `--photo` (read the ceiling plus one byte, refuse), the line ceiling
  derived from the largest legal encoded line as the bridge's host
  input derives its own, an over-long line drained and answered
  `input-refused`, the channel bounded with the reader blocking on it —
  built on #495 (5032e717, 4a5fd290: 256 KiB for `send -`, a
  1,245,184-byte line ceiling, six times the 196,608-byte decompressed
  bound plus 64 KiB, a channel of four; d4a2249a caps a line's `ref` at 256
  bytes), the README stating the bounds. And no site orders
  contacts under the locale's collation the contact-cards design §6.2
  requires — the Contacts list sorts by Unicode lowercase then code
  point with a contact-id tie the design does not have, the Peers
  rows' names the same way by the add-a-peer design's interim, and
  the store, the model and the command line by byte order, four
  orders that disagree on case: ruled 2026-10-27, human-client-ui.md
  §3 "How contacts are ordered" (one collation function of the model,
  ICU4X's collator, the root order until the localisation contract
  gives a locale, §6.2's route tie, pages of that order) — built on
  #494 (c04b4bf1: one `contact_order` in ui-model over ICU4X's
  collator with a root-only data provider, the four sites moved onto
  it, the store ordering nothing a person sees; APK +280,080 bytes,
  Linux archive +711,753 gzip, measured in #494's description), the rule landed with ux-designer-01's
  add-a-peer revision on #493.
- The fresh-pair row's one-sided step in the other direction (B
  trusting first) was not run; which side dialled in its step 3, and
  from which source, is not told apart (the peer cache was on):
  p2p-network-dev-02's (j69). The run through Scan of 2026-11-10 left
  both as they were: its file's "What this run does not prove" names
  the B-first step and the source of the dial, and its rows, both
  ended `connected`, do not tell the sides apart.
- SPIKE-011's items not established and carried to step 3 (SPIKES.md):
  the rewrite of the store key on a device, and its key file's refusals
  there (a missing, newer-version or truncated file refused by name, as
  the desktop measured), have no device record, and its Keystore
  sealing on a real Keystore had none until 2026-11-04 — the
  invalidated-key case runs against a fake Keystore, and the phone rows
  open the encrypted store under the real Keystore on both phones (#377
  is in each build they ran) without asserting it, and the identity
  key's run on the A40 on 2026-11-03
  (`apps/human-android/device-runs/2026-11-03-samsung-a40.md`) exercised the
  same `KeystoreCipher.kt` on a real Keystore under the identity's
  alias, the store key's alias not read there, and read on the same
  phone on 2026-11-04 (`apps/human-android/device-runs/2026-11-04-samsung-a40.md`,
  #560): `interweave.store.human-android` is sealed on the real
  Keystore, inside secure hardware (the TEE) by `KeyInfo`, and the
  store key file kept its digest across a PIN change, a fingerprint
  enrolment and the cold starts between, so the sealing is shown, the
  key file's persistence with it, and the key file's refusals and the
  rewrite on a device are not — rust-ui-dev's, a device row; the
  system-libcrypto build is not pinned, the workspace selecting
  `bundled-sqlcipher-vendored-openssl` — rust-ui-dev's, when a build
  needs it.

## 30. Stage 22 — several user identities in one client

Recorded 2026-10-21 on the owner's direction of that day ("a user should
have multiple network identities"; "An EndpointId should match a user
identity. One user of the app can have many user identities on the same
phone. So for any EndpointId he can add a display_name and a photo"); the
decision is ADR-0061. As recorded, this section opened nothing by itself:
the stage was to open on the owner's word, after §29 or beside it, the
status value staying the lowest open stage. It is numbered after §29 so
that no citation of §23–§29 moves.

**Opened 2026-11-19, on the owner's word of that day** (in session, to
architect-cto, who was handing the Rust lanes their next work: "if you
have no item for interweave open stage 22"; read from `main` at
3f9af2fd7, the plan's carried items had left p2p-network-dev one test
job, rust-services-dev none, and rust-ui-dev the identity notes' unbuilt
notices alone, so the condition was taken as met for the lanes with
nothing). **The stage runs beside Stage 18 and Stage 19 from the landing
of this paragraph**, as §29's Stage 21 ran beside Stage 17 and §22's
Stage 19 runs beside Stage 18. The status value stays the lowest open
stage, `stage-18-adversarial-security-gate`, and this record is the
authorisation for the stage's work (`AGENTS.md` §3): no new crate, as
Activate says. The precedent's two constraints hold: no
`Proof::Stage(22)` deferral and no `stage-22` deadline is written while
the stage runs beside the open one, since the guards expire a deferral
only once the status passes it. The order is Activate's and is not
loosened by the opening: p2p-network-dev's ADR-0067 batch first, as its
own PR, then the administrative add, remove and set_advertise methods,
then steps 1–3 (from 2026-11-25 the part of step 1 that calls none of
the three may land before them with the first identity alone, the
dated note of that day below), none of which is built against a label; what
rust-ui-dev and rust-services-dev do before that batch is on `main` is
the work that names no EndpointId's form (step 4's acceptance criteria
as a proposal, the §Logical tables review as a text, the bridge's
inventory of what carries a label). The release that carries the batch
is the next MINOR, the fleet re-rendered with keys at that update (the
owner's word of 2026-10-28; fabric-coordinator's renderer change waits
on `transportctl endpoint init` reaching `main`).

**Where the clients stood (2026-10-28, the owner's observation).** On
`main` that day the Android app and the desktop held one user identity, the
profile's first human endpoint (`human` as provisioned), and one own card: "Your card" was that
identity's. Nothing in either client could make a second EndpointId,
since the administrative methods that add a configured endpoint, remove
an added one and set its advertising were in no contract then
(`LOCAL-IPC.md` had `admin.endpoints.list`, `revoke`, `set_enabled` and
`set_default`, and the plan's step 1 said no second identity existed on
either platform until they landed). Several identities in one app, each
with one own card different from the others, is this stage's work and
no earlier item's: the methods under Activate first, then steps 1–3.
The owner's word of 2026-10-28 kept it in the roadmap and opened it
not yet; it opened on the word of 2026-11-19, above. Since that day:
`admin.endpoints.add`, `remove` and `set_advertise` are in
`LOCAL-IPC.md` (IPC 3.0, A 2026-11-20) and built, and the desktop
makes a second identity from its add form, the second change of the
add form's batch (2026-11-28; the note of 2026-11-27 below). The
Android app still holds one identity: its Add, and the command-line
client's create verb, are carried by name in that note. (Both
overtaken: the create verb by 569473587, Android's Add by #811, on
`main` from 2026-12-03 at 2aa009187.)

### Objective

A person holds several user identities on one node, each an endpoint
whose EndpointId is derived from its own key pair (ADR-0067, A
2026-10-28) with its own display name and photo; the client presents
them, every conversation speaks as exactly one and says which, a contact
is one remote identity, and what identities of one node share is said
on the identity settings and the contact page. Nothing of this touches
the wire but the EndpointId's grammar, which ADR-0067 derives from the
key in the batch that comes first under Activate: the PeerId stays the node's one identity, and the counterparty
learns which identity spoke from the `source_endpoint` the direct
protocol already carries.

### Prerequisites

§29's steps 1–2 on `main` (the card and the contact flows, which gain the
identity dimension here rather than being built twice). No spike:
several leases in one runtime, a session per lease and `source_endpoint`
on every direct message exist and are tested.

### Activate

First, and in p2p-network-dev's lane as its own PR, ADR-0067 (A 2026-10-28): the `EndpointId` type and grammar derived from the endpoint's key as the PeerId is from the node's, every fixture family that carries an EndpointId regenerated, the profile's endpoint entry by key reference with its local alias and the loader's derivation and refusals, `transportctl endpoint init` and `endpoints list`, `transportctl endpoint adopt` for a key the release before sealed under a label (ADR-0067 decision 4, A 2026-11-19), the trust methods' endpoint dimension (in IPC 3.0 itself under ADR-0017's pre-release rule, no minor, and so built before the stage's release is tagged; ADR-0067 A 2026-11-19; the text architect-cto's), the endpoint overlay's per-endpoint `inbound`/`outbound` sets (an identity's set lives there and is never inherited, the first identity's seeded once at the client's first run), the schema majors ADR-0067 decision 7 names (endpoint-id and endpoint-config `2.0.0`, every schema that `$ref`s the id), `/interweave/direct/3.0.0` and IPC major `3`, and the `PeerTrustPolicy` that derives the admission set as the union of the operator's list and the overlay's per-endpoint sets, each endpoint's effective set at the route as ADR-0067 decision 6 orders them — nothing below is built against a label, and the release that carries it is the next MINOR, the fleet re-rendered with keys at the update (the owner's word of 2026-10-28). Then, no new crate. The work lands in `crates/human/app-core`,
`crates/human/ui-model`, `crates/human/ui-slint`, `crates/human/store`
(the §Logical tables review: `conversation_index.local_endpoint_id`,
`contacts.local_endpoint_id` and `contact_routes.local_endpoint_id` with
existing rows backfilled with the first identity's EndpointId, the derived one since ADR-0067, `own_cards` keyed by EndpointId,
one contact per local identity and route; ruled 2026-11-19 as STATE.md's
schema v14, which puts `local_endpoint_id` on the three retention tables
and `read_pairs` too, and whose migration rebinds a stored remote label
by its recorded key or discards it, ADR-0067 decision 7 A 2026-11-19), the two
graphical clients and the command-line client under `apps/`,
`profile-config` (the Android profile's authored endpoints as a list,
the one `runtime.android.endpoint` field becoming its first entry, a
disabled entry allowed while another is enabled and the composed-profile
check asking for one enabled identity rather than the authored one; the
authored `human` endpoint provisioned with `advertise: false`, every example profile that declares
`human` likewise, `human-client-model-b.md`'s directory example and
suggested profile marked as superseded by ADR-0061 decision 5, and an
existing profile's authored `human` turned off by the `advertise` delta
the client asserts at every acquisition of the identity's lease, a
reconnect after a daemon restart included, before it takes that lease,
through `set_advertise` or the embedded host (ADR-0028 A 2026-10-21),
`config.yaml` unrewritten and the desktop upgrade test's no-rewrite
assertion widened in step 1 to allow exactly that delta — and, across the Stage 22 release itself, the case rewritten for the clean break (ruled 2026-11-19): on the previous release's profile the daemon refuses the start by name, `EndpointIdNotDerived`, naming for each entry the command that applies and the entry to write — `transportctl endpoint init` for both entries of the committed tree (`test-data/upgrade/d3a193e9`, `human` and `claude`), which holds no `identity-keys/` (corrected 2026-11-22: this sentence named `endpoint adopt`, a path no committed tree proves, none holding an `identity-keys/<label>.key`; adopt is a limit of this case by name, proved by `apps/transportctl/tests/endpoint.rs`'s `adopt_*` cases and the loader's `the_retired_id_names_adopt_or_init_by_the_old_files_presence`, not end to end); after the named commands and the entries written by the test as the operator it starts, the endpoint the tree's overlay turned off by its label reads disabled under its new id, the test having written nothing in that file (`ENDPOINTS.md` §Configured endpoint set, A 2026-11-22), and the assertion is that no program wrote `config.yaml`, which differs from before by those entries alone; the daemon's half rides p2p-network-dev's first batch, and the half that opens a store of the release before rides rust-ui-dev's schema v14, the case saying in its own comment which PR completes it; an identity the person creates on either platform lands in the
endpoint overlay's `added` member, never in the authored file), the overlay's
`added` and `advertise` members in the runtime's loader — their
normalisation and the profile's 64-endpoint bound over authored and
added together
(ADR-0028 A 2026-10-21) — and — in
p2p-network-dev's lane, in IPC 3.0 itself under ADR-0017's pre-release
rule, no minor, and so built before the stage's release is tagged
(ADR-0061 A 2026-11-24 (ii)) — the
administrative methods that add a configured endpoint, remove an
added one and set an endpoint's `advertise` (`admin.endpoints.*`,
LOCAL-IPC.md), with `ENDPOINTS.md`'s registration
sentence gaining the administrative path in the same change.

### Implement in order

1. **Identities in the shared crates and the desktop client**
   (rust-ui-dev): an identity is an endpoint with its card; the client
   holds one data session and one lease per identity it presents; create,
   rename, set the card, set the default and remove through the admin
   connection (no second identity on either platform until p2p-network-dev's add, remove and set_advertise methods under Activate land — a hand-authored endpoint is a route, not an identity, ADR-0061 decisions 1 and 2; the desktop upgrade test's no-rewrite assertion (tests/desktop-e2e release.rs) widened in this step to allow exactly the `advertise` delta in the endpoint overlay);
   a new conversation speaking as the identity in front, named before
   the first send, and the identity shown on every conversation; the identity verbs of the command-line client
   (ADR-0061 decision 7).
2. **The conversation and contact model** (rust-ui-dev, shared crates):
   `{local EndpointId, remote route}` as the conversation key for life;
   a contact per remote identity held by the local identity that
   accepted it, at most one route per PeerId under a contact, the
   contact page showing the PeerId and the identity in front's contacts
   that share it; the client operating as one identity at a time, named from the second
   identity on on every acting
   surface, the explicit switch (ADR-0061 decision 9); Share sending the conversation's identity's card with no
   chooser; `human-client-ui.md` §3 and §4 as amended. The 64 remote endpoints per PeerId are counted per identity from this step (HUMAN-CHAT.md, A 2026-11-19), so the texts that count them over every identity change with it: `design/2026-10-27-start-window.md` §3, its §9 `NotSentEndpointLimit` row and its acceptance item 11b (ux-designer's), and the string in `crates/human/ui-model/src/labels.rs` ("the limit for all its identities and contacts together"). Move (ADR-0059 decision 4, A 2026-10-21 (ii)) moves one route between two contacts of the identity in front and is the first flow that puts a second route under a contact; it lands with a route-delete control on the contact page beside it (ux-designer's to place), and makes `contacts route delete`'s success path reachable, which batch 4 (#429) proved over a seeded second route only (ADR-0059 A 2026-10-25 (v)). Carried from §29 (ruled 2026-10-31, DECISION 01a19125-9eb5): the conversation's record that a card of the identity may have left this device (ADR-0063 decision 1, A 2026-10-27, `Cancelled { may_have_reached: true }`), read by a replacement identity's share-again list over the old EndpointId's conversations, and the old-key own-card row across a restart (#467 R5), the old identity's by its conversation's `local_endpoint_id`; neither needs a key epoch per row. Not built as of 2026-11-23 (rust-ui-dev-02's INFO 01a20a42; their store supply at cf88710ed, folded into the batch at e876e4f7e): the replacement of an identity whose key is lost or refused (`design/2026-10-24-identity-key.md` §5, its part 2; `human-client-ui.md` §13's bullet for it; STATE.md's replaces record and share-again list). No act of the client minted a replacement's key, the store held neither record, and the design's Q-bound (its §12) was open (answered 2026-12-01: STATE.md's share-again list holds at most 4,096 rows, A 2026-12-01, and the design's §12 records both answers; the act itself stayed unbuilt); until the act lands, such an identity shows `KeyNoNewKey` and offers no action, the design's part 1 (the act landed on the desktop after that date, the first identity's with #838 on `main` at 3e37e22e3; the notes of 2026-12-02 and 2026-12-05 below say what is built and where). The §13 bullet is a criterion of step 4 and so of exit gate (a), which it holds open until its tests are green on `main` or the owner carries it by name. Not built as of 2026-11-24 either (rust-ui-dev-02's INFO 01a20ce6; the client's lease rule at 880100fe9, on `main` with the batch): the explicit switch on the desktop. The client leases the identity its store speaks as and no other, and the desktop's store opens as the first identity (`apps/human-desktop/src/startup.rs`), so a desktop whose first identity is turned off (ADR-0061 decision 7: turned off, never removed) is refused its session at start, the refusal on screen, and leases no other endpoint in its place (`tests/desktop-e2e/tests/human_app/kept_disable.rs`, whose second endpoint is an authored entry; the desktop reads its candidates from `config.yaml` alone, so an added identity was never one); before that rule the start took the next authored endpoint it could lease, a walk no architecture text had named. Until the switch lands a person in that state turns the first identity on again with `transportctl endpoints enable <id>`, over the administrative connection, which takes no lease. This is the exit gate's "first identity turned off and never removed, listed as off" case on the desktop, and it holds gate (b) open until the switch's test is green on `main` or the owner carries it by name. (Overtaken for a desktop that holds an added identity that is on, by #830 on `main` at 587c92f95: it starts with that identity in front and the first listed as off, or, where the store last had the first in front, with the first in front and refused its lease, no refusal as the session's notice; the note of 2026-12-04 in the census below, which also says what of this is not proved.)
3. **Android** (rust-ui-dev): one in-process session and lease per
   identity in the one embedded runtime (ADR-0041 A 2026-10-21), the
   identity switch in the app, identities created through the embedded
   host's configuration path.
4. **Acceptance criteria** (`human-client-ui.md` §13) for steps 1–3,
   proposed by rust-ui-dev and ruled by architect-cto.

### Exit gate

(a) Steps 1–4 landed with their tests green on `main`, and the
administrative add, remove and set_advertise methods on `main` with their contract rows
(p2p-network-dev's PR); (b) the conformance cases, by name: a
conversation cannot change identity, and every message and card it sends
carries that identity's `source_endpoint` and no other, measured at the
counterparty; with two identities held a new conversation speaks as the
identity in front with no chooser, and a client with one shows no
identity control; a card received on a second endpoint of a
PeerId this identity knows creates a second contact and the proposal
names this identity's contact sharing its node, consulting no other
identity's; a contact never holds two routes of one PeerId; a direct
message reaching identity B from a route only A holds as a contact is
titled by the short PeerId, and B's Accept on that route creates B's own
contact with A's unchanged; an identity's endpoint is created with
advertise off, the authored `human` endpoint's advertise is off after
provisioning and, on an existing profile, after the client's `advertise`
delta in the endpoint overlay (ADR-0028 A 2026-10-21), re-asserted at
every lease acquisition before the lease — observed from the daemon's
side: with `advertise: true` authored and `set_advertise` made to fail,
no lease is granted and the client says why (of an error the daemon
answers; a publish the runtime did not take is the reconnecting state,
retried with no notice and no lease: ADR-0061 decision 5, A 2026-11-30,
and the note of 2026-11-29 below); with it made to block, no
lease is granted until it returns; after a daemon restart with the delta
removed from the overlay in between, the client's re-lease asserts it
again, the same fail and block cases granting no re-lease, and a trusted
peer's directory query lists no identity — and the
endpoint directory lists no identity to a trusted peer; Remove, after one confirmation listing what
goes and saying that counterparties keep the contact they accepted on
the removed route (ADR-0061 decision 7 A 2026-11-04; the add says
nothing of it), deletes an added identity's endpoint from the overlay, removes its
conversations, its pending outbound (attempted no further, a
may-have-reached row named), its contacts and its card, has no undo, and
is absent on the first identity and on the default; turning the first
identity off is allowed once another is enabled, the composed-profile
check passing with the authored entry disabled; the lock
screen's redacted notification names no identity, is one entry whatever
the number of identities with news, and opening it after the unlock
switches to the one identity with news or opens the switcher naming
the identities with news and switches nothing (ADR-0061 decision 9 A
2026-11-04); the
identity settings and the contact page state what identities of one node
share (ADR-0061 decision 5); a notification names the identity it arrived
on and opening it switches to that identity visibly first, one with no
one identity (the desktop's redacted form, a group's summary) switching
to the one identity with news or opening the switcher and switching
nothing until the person picks; with two
identities held, no screen in front of one shows the other's
conversations, contacts or card, and a share, an Accept and a new
conversation run under the identity in front and no other (the
owner's rule, ADR-0061 decision 9); the add refused at the profile's 64-endpoint bound, by name;
the first identity turned off and never removed, listed as off; an
agent's or another authored endpoint offered as no identity; after a
discard of the store the first identity and every added one still
held, named by their labels; a data session that
names an unconfigured endpoint is refused as today; every action of
steps 1–3 driven from the command-line client in a shell with no display.

Carried here on 2026-11-21 from the closes of Stage 18 (§21) and Stage
19 (§22), as the one stage then open. None is a clause of this stage's
exit gate; each is held by the lane named, and a run that lands is a
dated note in this paragraph: S21-12's owed case, a `user-presence`
seed key invalidated on a device (p2p-network-dev-02, with the owner
at the phone); C-06, the rendered relayed-path indicator live on the
Android↔desktop path (rust-ui-dev-01); the host Validate rows run
against `v0.4.0`'s archive (rust-ui-dev-02); the Android update in
place from `v0.3.0` to `v0.4.0`, the same PeerId from the same store
(p2p-network-dev-01).

**2026-11-23, S21-12's owed case: passed on the Samsung A40 (API 30).**
`an_invalidated_user_presence_key_opens_on_k1_and_mints_nothing`
(`tests/android-e2e/tests/identity_lines.rs`), run by p2p-network-dev-02
with the owner at the phone
(`tests/android-e2e/runs/2026-11-23-samsung-a40-s21-12-invalidated-key.md`,
#745). With a `user-presence` identity made for the run, the owner
removed the screen lock and set the same PIN again; the seed key's
alias stayed and was refused (`UnrecoverableKeyException`), and a cold
launch opened on K1, the recovery page with ADR-0043's warning, with no
credential prompt and no service, the identity record byte-equal to the
one read before the change. The row's step cell reads `—` since that
pull request, and the item is no longer owed. Its limits, by name: the
pass is the case as at `4ef7723fc`; the wait for a quiet window before
the K1 reads and the lock reader bounded to user 0's block, both added
in the review of #745, have run on no phone. One phone: an A40, API 30,
One UI, no StrongBox. The invalidating change was the PIN's removal,
not a biometric enrolment or removal. No phone at API 31 or later ran
it, where the alias may be deleted instead of kept; the app opens K1
for a missing key and an invalidated one alike, and the run did not
read which of the two the app itself saw. No restore from the recovery
phrase followed K1. What the person sees on K1 is not shown: the window
is `FLAG_SECURE`, so K1 and its warning were read from the app's trace
and not from the frame.

**2026-11-23, the Android update in place from `v0.3.0` to `v0.4.0`:
run on the Pixel 9a (API 37), the PeerId the same after it.** Run by
p2p-network-dev-01 with the owner at the phone
(`packaging/android/evidence/2026-11-23-v0-4-0-update-in-place-from-v0-3-0.md`).
The phone's app was uninstalled with its data first (DECISION
01a20039, for this run), the published `v0.3.0` APK installed, and the
owner took Create and read the PeerId in the app. The published
`v0.4.0` APK then installed over it (`adb install -r`, `Success`,
versionCode 3 to 4, the release signer before and after, the
first-install time kept), the updated app started its runtime within a
second of its first start with nothing tapped and no onboarding, and
the owner read the same PeerId again. Both APKs are the release assets,
checked against their `.sha256` assets. The item is no longer owed as
§22 carried it. Its limits, by name. One phone: the Samsung A40 held
`v0.4.0` already and nothing was installed or run on it. Create only:
no Restore ran before or across the update. The store held only the
identity Create made, no conversation and no contact, so "the same
store" is shown for the identity record and for nothing else a
`v0.3.0` store can hold. No peer was reached before or after: the
start says the runtime is up, not that a peer met that PeerId. Both
PeerIds are as the owner read them on the phone, the window being
`FLAG_SECURE` and a release build not debuggable; the host read the
log and `dumpsys`, and what else the person saw after the update was
not read. The runtime stopped shortly after each start, cleanly, and
the record does not say why.

**2026-11-24, owed before this stage closes: the key-change flow's
removal.** ADR-0067 decision 5 withdrew the key change, and since
rust-ui-dev-02's supply `7b641aa38` a card whose key does not derive
the `source_endpoint` it arrived on is malformed
(`KeyNotSourceEndpoint`), so no card reaches the proposal. The flow's
code and its tests were still in the tree at that commit, and
`tests/SECURITY-MATRIX.md`'s TM-52 and TM-55 rows name them as guarding
nothing. Their removal is rust-ui-dev-02's own pull request after the
Stage 22 batch merges. With it goes the second half of
`a_key_change_is_made_and_accepted_only_on_its_flags_across_two_daemons`
(`tests/desktop-e2e/tests/human_cli.rs`), which makes a new key under
the same endpoint and shares the card again: the check refuses that
send, so the half fails by construction once the case's earlier
failure, a missing key file at the batch's base (rust-ui-dev-02's
report, REPLY 01a20abb; not run for this note), is fixed. The cut is
made no later than the change that fixes that key path. The test's
name in §29's record above and in `apps/human-cli/README.md` changes
with it, as a dated note there.

Discharged 2026-12-02 by rust-ui-dev-02's removal (their j146). The
end-to-end case's key-change half had gone on 2026-11-24 (`5a56206bc`,
the case now
`a_first_card_is_accepted_the_only_route_is_kept_and_a_damaged_key_file_is_shown`).
The removal takes the rest: the store's third key standing and its
replace, the model's and the screen's key-change label and field, and
`key.state` `changed` in the command line's JSON, with
`a_changed_key_is_a_key_change_and_accepting_it_replaces_the_key_on_that_route_alone`,
`a_card_replayed_under_the_key_its_route_changed_away_from_is_a_key_change_back`
and
`a_key_change_is_read_before_accept_with_both_fingerprints_and_accept_has_no_focus`.
What stands in their place: a route's recorded key is not replaced,
and a recorded key that differs from its own route's card is a damaged
row, refused as corrupt with nothing written
(`crates/human/store/tests/contacts.rs::a_recorded_key_that_differs_from_its_routes_card_is_refused_and_nothing_is_written`);
the screen's fingerprint-before-Accept reading is
`a_proposals_fingerprint_is_read_before_accept_and_accept_has_no_focus`.
STATE.md's `contact_routes` line, `human-client-ui.md` §13's
key-change bullets, §29's record above and TM-52 and TM-55 are
restated in the same change.

**2026-11-24, owed before this stage closes and before any release
from a tree that runs schema v14: the migration notice.** The Stage 22
batch's store writes the `v14_discarded` row with what the migration
discarded and has its read and its delete
(`HumanStore::discarded_at_v14`, `forget_discarded_at_v14`), and at the
batch's head no client calls either: only tests read the row (the
blind review of the batch, finding C-F2; grep of that head). So a
person whose store the upgrade cut is told nothing by that tree, which
is what `human-client-ui.md` §13's first Stage 22 criterion and
`clients/human/STATE.md` §Migrations ask for ("at each open until the
person acknowledges"). The notice is deferred from the batch by name
and is rust-ui-dev's own pull request, on ux-designer's
`design/2026-11-19-stage22-migration-notice.md`, a proposal until that
change. The order loses no notice: the row is deleted on the
acknowledgement and on nothing else, so the build that brings the
notice finds the row an earlier build wrote. What binds until then: no
release is cut from a tree that runs v14 and shows no notice, since a
released upgrade that discards a person's pending messages without a
word is the case the criterion exists for; and the stage does not
close without it.

*Met 2026-12-01.* The notice reached `main` with #807 (merge
8b5c78775, rust-ui-dev-02), on the desktop and on Android: the app-core
facade reads the row at the starts of a session, shows its counts
until the person's OK and deletes it on that OK. After an OK the
notice is not shown again in that process, also where the store
refused the delete and the row stays: on the desktop, whose one
roster lives as long as the process, no later start reads the row;
on Android each start of the service builds a new roster, whose
start reads the row again, and the hub and the view keep the OK for
the process (`a_model_made_again_after_ok_shows_no_notice`). A new
process shows a row that stayed. What this note owed is carried by
`crates/human/app-core/tests/migrated.rs`:
`the_start_carries_the_counts_and_ok_deletes_the_row`,
`without_ok_the_row_outlives_the_session` and
`an_acknowledgement_the_store_refuses_leaves_the_row_and_degrades_the_session`;
a row the client cannot read is not shown at that start and stays
(`a_row_that_cannot_be_read_shows_no_notice_and_stays`). So a tree
from that merge on shows the notice, and the bar on a release from a
tree that runs v14 is lifted for it; `clients/human/STATE.md`
§Migrations says the deferral in the past tense from the same day.
What that pull request's own account leaves unproved, not run for this
record and carried to the stage's close: the notice on a phone (the
Android target is checked for its build and no device run was made),
the desktop's screen-reader reading order, and its two rendered
desktop cases, which need a hooked build and are run by hand, not by
CI.

**2026-11-25, step 1's wiring may land before the administrative
methods, with the first identity alone.** Ruled for rust-ui-dev-02
(their QUESTION 01a21199-ebc6 and REPLY 01a2119d-6077; architect-cto's
REPLY 01a2119c-3445 and 01a2119e-dea5). Activate's order protected two
things: nothing built against a label, met since the ADR-0067 batch
reached `main` (#752), and no second identity before the add, remove
and set_advertise methods, which this note keeps by a condition in
place of the order. The part of step 1 that calls none of the three
methods (a session and a lease per held identity, the identity in
front, the switch) may be built and may land before them when a build
from that head holds the first identity and no other and behaves for
it as `main` did before the wiring. Exit gate (a) is unchanged. What
holds until the change that calls `set_advertise` lands (as first
written this read "until the methods are on `main`"; they reached
`main` the same day with no program under `apps/` calling them, and
the condition was ruled again on rust-ui-dev-02's QUESTION
01a213dc-a358, architect-cto's REPLY 01a213e0-6fd7):

- The held list is the first identity alone. An entry in the overlay's
  `added` member is not leased by a graphical client, whatever its
  `advertise` says: before the add method nothing but a hand edit can
  have written it, and a hand-written endpoint is a route, no identity
  (ADR-0061 decisions 1 and 2), and that stays so while no program
  calls the add method, whether the method is on `main` or not. The
  clause ends with the one change that builds ADR-0061 decision 5
  whole: the assertion before every lease, the first identity's
  included, the refusal with its notice, and the added entries held.
  An added entry is not held by a build that makes no assertion, and
  the assertion is not built for the first identity alone as a change
  of its own. The stage does not close with decision 5 unbuilt.
- The first identity leases as on `main`, with no `advertise`
  assertion and no new refusal: the assertion and the refusal of a
  lease it guards arrive with the call to `set_advertise` (ADR-0061
  decision 5), not before it.
- The control that creates a second identity is reachable in no build,
  on either platform or from the command line, until every trust act
  of that client carries the endpoint of the identity in front and the
  first identity's seed has run (Activate; ADR-0067 decision 6). An
  endpoint-less trust act writes the operator's list, which reaches
  every inheriting endpoint and is no identity's set, so trust per
  identity lands before Add or with it, the methods being on `main`
  or not.
- The command-line client's `--endpoint` stays as #752 left it: one
  run leases the one entry it names, any entry admitting
  `human-client`, authored or added (`ENDPOINTS.md` §Configured
  endpoint set, A 2026-11-19), and its store speaks as that entry, so
  a run writes no row under an identity it does not lease. Such an
  entry is leased with no `advertise` assertion, as the first
  identity's is. In the change that builds the command-line client's
  identity verbs (step 1), `--endpoint` resolves within the held list,
  the first authored `human-client` entry and the overlay's added
  entries admitting it, and a later authored entry is refused by a
  name of its own, as configured and no identity of this client
  (`human-client-ui.md` §13). Not verified as of this note: whether a
  deployed profile names a second authored `human-client` entry that a
  script leases by `--endpoint`; fabric-coordinator is asked before
  that change lands, and a yes makes it a release note.

**2026-11-26, the advertise assertion: who asserts, and what an
unanswered assertion is.** Ruled for rust-ui-dev-02 (their QUESTION
01a216b4-60bd and REPLY 01a216e8-079b; architect-cto's REPLY
01a216b6-6939 and 01a216e9-5ee3), for the change that calls
`set_advertise` (ADR-0061 decision 5). With that change the second
bullet of the note of 2026-11-25 ends, as its condition says: the
first identity is asserted unadvertised before every lease. Its first
bullet ends when the same change holds the overlay's added entries,
and where its fourth compares the command-line lease to the first
identity's, the comparison is to the lease as it was on that day.

- **Who asserts.** The assertion is a port of the graphical client's
  transport facade: the administrative connection on the desktop, the
  embedded host on Android. A graphical client is not composed without
  it, by type and by no switch that defaults off. Android was allowed
  to follow in a change of its own, holding the first identity alone
  until then; as rust-ui-dev-02's branch stood when this note was
  written, both platforms compose the asserting facade in the one
  change. The command-line client makes no assertion: `--endpoint`
  leases the entry as authored, since a deployed profile may author an
  entry advertised on purpose and a script's run is not the place
  that changes it.
- **How.** `set_advertise` to false is sent at every acquisition with
  no read before it: a value already in effect writes nothing
  (`LOCAL-IPC.md`, the endpoint set's methods), so a read would add a gap
  between the answer and the lease and nothing else.
- **A daemon that is not there is reconnecting; a daemon that answers
  an error is the refusal.** The administrative connection that cannot
  be opened or ends before the answer, a daemon shutting down, and an
  answer that did not come in time take no lease and are retried at
  the pace a lost session is, each attempt asserting first. Were they
  the refusal, whose way on is the person's Try again, the re-lease
  after a daemon restart that exit gate (b) asks for would wait on the
  person. Any other error the daemon answers, a method it does not
  speak included, is the refusal with its notice, and nothing retries
  it on a timer. `Overloaded` is neither: it is the no-room state of
  the note below, retried. `human-client-ui.md` §13 carries the line
  (A 2026-11-26).
- **Two things the line cannot tell apart, accepted.** A missing
  administrative socket beside a live data socket reaches the client
  as a daemon that is down, so it reads as reconnecting and is retried
  without end, with no lease taken. A publish the runtime did not take
  is answered `BackendUnavailable` (`LOCAL-IPC.md`, the endpoint
  methods' errors) and reads the same; that is safe because the
  runtime publishes on every call, so the retry's assertion is not
  answered as already in effect while the directory still holds the
  old value.
- **What exit gate (b) still asks.** The fail and block cases may be
  proved in this change against a scripted administrative port, and
  on Android against the in-process runtime the service leases from.
  For the desktop the gate's "observed from the daemon's side" stays
  unmet for those cases until a test drives a real daemon whose
  publish is made to fail and to hold; whether the hold p2p-network-dev
  built for the one-at-a-time publish (#770) serves is theirs to say.
  The stage does not close on the scripted port alone. (Answered, and
  "a real daemon" withdrawn for these cases, by the note of 2026-11-29
  below.)

**2026-11-26 (ii), the desktop holds the added identities, and an
identity whose key is missing is leased.** For rust-ui-dev-02 (their
REQUEST 01a217b6-930e) and ux-designer-01 (their QUESTION
01a217b8-da3b), read at rust-ui-dev-02's branch head 553f9d801. The
first bullet of the note of 2026-11-25 ends with that change, as its
condition says: the assertion before every lease, the refusal with its
notice and the added entries held are one batch.

- **What the desktop holds.** The first authored entry admitting
  `human-client`, then every entry of the overlay's `added` member
  admitting it, ordered by their own card's creation with the
  EndpointId breaking a tie, an identity with no card after those
  with one (`human-client-ui.md` §13, the held list's order; as this
  note was first written it said "in the overlay's order", which is
  the order the profile is read in and not the held list's); each is
  asserted unadvertised
  and then leased. A later authored `human-client` entry is a route
  and is not held, and an added entry of another client kind is not
  held (ADR-0061 decisions 1 and 2; `human-client-ui.md` §13). The
  default among them is the overlay's effective default when it is
  held, else none.
- **An overlay that is present and does not read stops the start.**
  It is not read as an overlay with no added entry, since the client
  would then show a held list the file may contradict. The desktop
  refuses the start naming the file, with the exit class of a
  configuration error, and of a privacy refusal when the file is
  reachable by another user. An absent overlay is the first identity
  and nothing else.
- **A key that is missing or refused takes no lease away.** ADR-0067
  decisions 3 and 5 and `ENDPOINTS.md` §Configured endpoint set say it
  of every endpoint: the entry holds its lease and its routes and
  signs nothing, and the client says so. So an added identity in the
  key-missing state is asserted unadvertised and leased as the first
  is, sends and receives, and cannot share its card until the person
  replaces it (ADR-0067 decision 5). architect-cto's REPLY
  01a216b6-6939, item 4, said "not leased, not asserted" of such an
  entry; that was wrong against the record and is withdrawn here, the
  rest of the item standing (held, not dropped, given no key). As
  the branch stood at 553f9d801 it built the withdrawn reading: an
  identity other than the first whose key did not open took no lease
  and made no assertion, while the first leased with its key missing.
  The change does not land so, and no state of its own is drawn for a
  key-missing identity that holds no lease.
- **Android.** No program under `apps/human-android` reads the
  overlay's added entries into a held list at that head: the phone
  holds the first identity, asserted, and the added ones follow with
  step 3. The stage does not close before that.
- **What stays from the note of 2026-11-25.** Its third bullet, whole:
  the control that creates a second identity is reachable in no build
  until every trust act carries the identity in front and the first
  identity's seed has run. Until then an added entry is there where
  an administrative call from outside the client or a hand edit wrote
  it. Its fourth bullet, the command-line client's `--endpoint`, is
  unchanged.

A limit carried by name, which no text changes now: the identities a
client holds connected are counted against the daemon's IPC connection
limit, `ipc.max_clients` less what the client's own administrative
connection and every other local client hold (`LOCAL-IPC.md` §Multiple
clients, a limit on connections, not applications). The profile's 64
endpoints therefore do not all fit as connected identities even at the
limit's ceiling of 64; the default of 16 holds fewer. An identity past
the limit is shown as one that cannot act now and is retried
(`human-client-ui.md` §13), which is a state the person can read and
no loss of what the others hold. Whether the limit rises, or a session
comes to carry several leases, is a decision for the first report of a
person who meets it, on the embedded runtime as on the daemon.

A second limit carried by name, ruled 2026-12-06 for
p2p-network-dev-02 (their QUESTION 01a24d76-1f6b; architect-cto's
REPLIES 01a24d7a-b8b8 and 01a24d7e-e48b, the owner's word of that day
leaving the question to architect-cto): a pending row removed from the
store behind a live client stays in that client's view as it last
showed it until the process ends. A pending row leaves the store by
three statements: the delete that each terminal settle and each cancel
runs (`apply_outbound_durability`, `crates/human/store/src/store.rs`),
a Leave's delete of the identity's pending posts to the channel
(`leave_channel`, `crates/human/store/src/store/channel_joins.rs`) and
the rows' delete of an identity's Remove (`delete_identity_rows`,
`crates/human/store/src/store/identity_rows.rs`). Where another holder
of the store ran one of them, the client's retry pass, coming to the
row as its conversation's head, reads it by id, finds none and marks
it gone (`retry_due`, `crates/human/transport-client/src/client.rs`).
From there the row is not attempted again, holds nothing behind it in
its conversation
(`a_head_gone_from_the_store_holds_nothing_behind_it`), and is left
out of the count the Remove dialog tells as may have reached unless an
attempt of it is on the wire (`may_have_reached_count`;
`a_row_gone_from_the_store_is_not_counted_as_may_have_reached` for a
row a raw delete removed and
`a_row_a_leave_through_another_handle_removed_is_not_counted` for a
post a Leave removed, both in the crate's `tests/facade.rs`). No event
follows the mark, so the view goes on showing Sending or Unconfirmed
for a row nothing sends; the next start of the client reads its rows
from the store and does not list it. That is the limit, not a
behaviour ruled correct. `Cancelled` is not told for such a row: the
client holds neither that the person cancelled it, the other holder
having perhaps settled it as Accepted or Published, nor what the
remover knew of its reach. A terminal status that says removed
elsewhere, with no claim of a cancel or of reach, is the shape if this
is built. It is a `client-api` change with a label and a design, and
it waits on two live processes of the client on one store being a
state the client reflects, which no accepted text makes it
(`STATE.md`, "One client process, several identities"; ADR-0061's
history, the note of 2026-11-26 (iii), on what a second process holds
open) and which is not decided before this stage closes. The Leave
route is pinned through a second handle on the store file inside one
process, the test's stand-in for the other holder; no run had two
processes of the client on one store as this was written.

**2026-11-26 (iii), the first identity's seed is asked at each trust
connection, and the Add gate is each client's own.** Ruled for
rust-ui-dev-02 (their QUESTION 01a218c8-1a2e; architect-cto's REPLY
01a218c9-d4f6), read at their branch head 87b40c19a, which builds
trust per identity as a change of its own before the add form, as the
third bullet of the note of 2026-11-25 allows ("before Add or with
it").

- **When the seed is asked.** On every administrative connection a
  human client opens for a trust act, before that connection's first
  read or write, whichever held identity the act is made as, and for
  the authored first identity alone. It is not tied to the app's
  start: the seed is an administrative call, and at a desktop start
  the daemon may be down or the administrative socket absent, so a
  seed asked there and nowhere else is one a run can miss with nothing
  to ask it again. `admin.trust.seed` is safe to repeat and answers
  `present` with nothing written once the set is there (`LOCAL-IPC.md`,
  "The endpoint dimension"), so the copy is still made once and
  "a later run seeds nothing" (`human-client-ui.md` §13) holds as
  written. Where ADR-0067 decision 6, ADR-0028 and `ENDPOINTS.md` say
  "at the client's first run", that is the run in which a seed is
  first answered; `LOCAL-IPC.md` and §13 say from this note when it is
  asked. An added identity is given its own empty set at its add and
  is never seeded.
- **A failed seed draws no state.** A seed that is refused or not
  answered is dropped by the client, which shows nothing for it: the
  read or write that follows on the same connection names the
  identity's endpoint and says what failed, if anything did. A write
  before any seed was answered is allowed, since the daemon's first
  write for an endpoint with no set copies what the endpoint admitted
  before it applies the change (`LOCAL-IPC.md`, "The first write
  creates the set from what the endpoint admitted"), so the person
  loses no counterparty by it. Whether a seed was answered, `seeded`
  or `present`, is kept for the process run and in memory alone; a
  new run asks again.
- **The gate on Add is per client.** The third bullet of the note of
  2026-11-25 reads "every trust act of that client": the control that
  creates a second identity becomes reachable in a client when that
  client's every trust act carries the endpoint of the identity in
  front, and, in the run, once a seed was answered `seeded` or
  `present`. The desktop's Add does not wait for Android's, nor the
  command line's for either. A run in which no seed was answered
  offers no Create (2026-11-27, below; as first written, "offers no
  Add"); what the person reads there is the add form's design to
  say, and no state is drawn for the seed itself.
- **What the branch holds at that head, and what it does not.** No
  call without an endpoint remains on a human client's trust path, on
  the desktop and from the command line, which share the facade that
  `no_trust_call_reads_or_writes_the_operators_list` pins. The seed sits in the shared crates, so the
  phone's trust acts move with them; the test that pins it on the
  embedded host is rust-ui-dev-01's supply, asked by rust-ui-dev-02,
  and Android's half of §13's seed criterion is not met before it.
  No control read the gate at that head: the add form's change is
  where one does, the desktop form's Create from that batch's second
  change (2026-11-28: the roster of the shared client core asks the
  seed for an open form, and the form's model, `ui-model`'s
  `identity_add.rs`, offers Create on its answer). No Android screen
  sends a Create, so none reads the gate there (from #811, on
  `main` at 2aa009187, Android's add form does). Not ruled: an added entry written by hand with no set in the
  overlay. The first write's copy applies to it as to any endpoint;
  no client seeds it.

**2026-11-27, the add form: four rulings before it is built, and what
is owed with it.** Ruled for rust-ui-dev-02 (their QUESTION
01a21bb9-de87; architect-cto's REPLY 01a21bbc-0911) and for
ux-designer-01 (their QUESTION 01a21bc5-586d; REPLY 01a21bc6-1ba2),
read at `main` 2c0e5d9b4, where no program under `crates/human` or
`apps` called the administrative add or remove.

- **The gated control is Create.** The note of 2026-11-26 (iii) gates
  "the control that creates a second identity". The form that creates
  one may open in a run where no seed was answered; it offers no
  Create there, and before a seed is answered in the run it generates
  no key pair, writes no pending-add record and sends no add. The
  form may ask the seed itself, on an administrative connection of its
  own, at its opening and when the person asks again
  (`LOCAL-IPC.md`, `admin.trust.seed`, A 2026-11-27); no timer is set
  and none is forbidden.
- **`exists`, and the closing.** ADR-0061 decision 7, A 2026-11-27: an
  add answered `exists` is read back from the endpoint list and is no
  known refusal; an add form's closing settles the pending-add
  records, whether or not the list of identities opens.
- **The command-line client and an id a record names.** A data verb
  refuses an id a pending-add record names before it opens any
  socket: decision 7 has the client open no data session and hold no
  lease for such an id. The identity verbs, which take no lease,
  write no store row and take no lock, are unchanged. A limit carried
  by name: `identities default` naming such an id makes the discard's
  remove answer `default`, and the record is kept and settled again
  until the person moves the default. A second was carried from the
  review of the engine's change until 2026-11-28: `identities list`
  read the daemon's endpoint list and opened no store, which it could
  not while a graphical client held the store's lock, so it could not
  tell such an id from an identity, and §13's row was restated to the
  surfaces that read the store. Read at 9aaf554f7 the verb printed the
  daemon's rows for the entries `config.yaml` authors for this client,
  or for the one `--endpoint` names, so it printed such an id where
  the alias the add sent was named and not otherwise; a list that
  prints the entries the overlay added would have printed it wherever
  the daemon holds it. A data verb naming the id is refused as above.
- **`identities list` reads the pending-add records (2026-11-28).**
  Ruled for rust-ui-dev-02 (their question of that day, the fourth;
  read at `main` 67cc398c1), and the second limit above goes with it:
  the reason it was carried was the store's lock, and a read that
  takes no lock removes the reason. The verb reads the records
  through a read-only open of the store and prints no id a record
  names. Three conditions, each owed a test in the change that builds
  the read. The read takes no client lock, migrates nothing, writes no
  row and raises no marker, and a desktop start or write that meets it
  is neither refused for a held lock nor failed by it, measured
  against a client that is writing. A store with no pending-add table
  holds no record: the list is then the daemon's, and that is no
  fallback. A store that is there and does not open (its key, the
  engine, a newer header) is said on stderr and the rows are printed
  as the daemon holds them, the exit status staying the list's, so
  that a script tells an unchecked list from a checked one. Rejected:
  taking the client's lock when it is free, since a list that holds it
  can refuse a desktop start; and printing the added entries while
  skipping nothing, which is the limit itself. Where this note said
  the identity verbs open no store, they write no store row and take
  no lock. The list is the first identity and the overlay's added
  identities: a second human entry written into `config.yaml` by hand
  is no identity on any surface (§13), and the command line is one.
  Whether a data verb may name such an authored entry with
  `--endpoint` is not ruled. §13's unknown-outcome bullet is restated
  to every surface.
- **Owed before this stage closes and before any release from a tree
  where a client offers Create: Remove, in each client that offers
  it.** The form lands before Remove is built, in two changes of
  rust-ui-dev-02's: the record and its engine, which a person
  reaches nothing of, then the screens. From the second, an identity
  a person made is one no shipped program removes. `main` is no
  release, and the Stage 22 release is not tagged without Remove.
  The second change builds, with the form, the page of an identity
  that is not in front (`design/2026-11-04-identities.md` §6.2,
  step 4: a new identity's row always opens a page), without its
  Remove and its Make default (ruled 2026-11-28: a new identity is
  not the default and not in front, and the default binds no act
  but Remove's, so Make default lands with Remove and is owed with
  it). Carried by name past the second change: the command-line
  client's create verb, and Android's Add.
- **The bound, between the screens and Remove** (ruled 2026-11-28;
  restated 2026-12-01, the first clause being on `main`). As the
  second change landed, its list counted the identities it held and
  read no endpoint list for the count, so on a profile whose 64
  endpoints were not all held identities Add opened the form, and
  `IdentityLimit` showed from the add's `bound` refusal alone, which
  `human-client-ui.md` §13's bullet has as its second clause. That
  clause stands for a list gone stale: the form left after the
  refusal deletes its key and its record and sends no remove,
  `bound` being a known refusal. The first clause, Add not offered
  at the profile's bound with authored and agent endpoints counted,
  was owed with Remove's change, whose list read gives the count,
  and is on the desktop from 2026-11-30 (#800, merge e52564cfd): the
  model counts the endpoints of the newest list that answered,
  identities and routes together, whatever the number held
  (8408b1cf9,
  `add_opens_nothing_at_the_profiles_bound_whatever_the_number_held`),
  told of them by the roster, the model side and the desktop's facade
  thread (912466472, e1aef1296, bd771d0af). Its view test is from
  2026-12-01: the list draws the limit's line with Add opening
  nothing (#804, merge b9b24386a, 353314f55,
  `at_the_profiles_bound_add_shows_the_limit_whatever_the_number_held`:
  two identities held and 62 routes). Before a list answered the
  count is still the identities held
  (`before_a_list_answered_the_held_count_is_the_bound`), the
  refusal covering that moment. On Android from 2026-12-04 (#836,
  merge bf4a5a28b; this sentence restated that day): the network
  service's roster is built cleaning, each list moment tells the
  list's facts through the hub, and the view side hands them to the
  model, which counts the endpoints of the newest list that
  answered as the desktop's does (920641e78: over the real embedded
  host, android-platform `tests/changing.rs`
  `the_endpoint_list_names_an_added_identity_and_no_longer_a_removed_one`;
  at the view side
  `a_profile_told_makes_the_endpoint_list_the_bound`, two
  identities held and 64 endpoints listed opening no Add; before a
  list is told it shows Add open with two held, the held count as
  the bound being the model's own test above). As the first clause
  landed on the desktop, those facts reached a model through the
  desktop's facade thread and through nothing in the Android
  crates, and a model there counted the identities held; Android's
  Add, carried above, landed with #811 (merge 2aa009187, on `main`
  from 2026-12-03). Two limits on Android. The hub keeps a list
  told while no window is attached, for the next window to attach,
  and keeps no list a window took, so a window made again while
  the service runs counts the identities held until the next list
  moment, the list's opening being one. And by #836's own record
  nothing of it had run on a phone as it merged. The first clause of the design's acceptance 9 is claimed
  on the desktop by those tests, at the model and at the view, and
  on Android at the model by the view-side test; no Android test
  found draws the limit's line. Its second
  clause, `IdentityLimit` from the add's `bound` refusal on a list
  gone stale, is tested a layer at a time and not as the design
  states it: a scripted `bound` answer read as the limit
  (transport-client `each_answer_of_a_first_add_is_read_as_decided`),
  the limit's ending shown as its line in the model and in the view
  (ui-model `each_ending_shows_its_own_line_and_takes_focus_there`,
  ui-slint `each_line_is_a_focus_stop_revealed_and_read`); no test
  holds a stale list, none carries a `bound` refusal through
  app-core, and the leaving after a known refusal is tested with
  another refusal than `bound`. No test under `tests/` or the
  desktop program's own drives either clause against a daemon.
- **Not built as this note is written:** the form, the record, the
  refusal of a named id and `human-client-ui.md` §13's criteria for
  the unknown outcome and the record, which rust-ui-dev-02 proposes
  with the first change.

**2026-11-29, exit gate (b)'s fail and block cases on the desktop: the
hooked runtime behind the real IPC server.** For p2p-network-dev-02
(their INFO 01a226a1-a28b), read at `main` f3d112510.

- **The publish seams do not reach a daemon a test spawns.**
  `fail_publishes` and #770's `hold_next_endpoint_publish` are compiled
  under the composition's `test-hooks` feature, which `apps/transport-daemon`
  takes as a dev-dependency and
  `tools/checks/check_shipped_test_hooks.sh` holds out of the release
  graph. As this note was first written their one user outside the
  composition's own tests was
  `tests/android-e2e/tests/advertise_assertion.rs`, against the
  in-process runtime.
- **The gate names a side, not a program.** "Observed from the
  daemon's side" asks that the lease is read where it is granted and
  not taken from what the client believes. The note of 2026-11-26
  wrote "a real daemon", which is narrower than the gate and is
  withdrawn for these cases: the daemon program hands the composed
  runtime to `interweave-ipc-server` and adds the start and the stop
  around it, and neither is what a failed or a held publish
  exercises.
- **The shape.** The composed runtime with `test-hooks` on, served by
  `interweave-ipc-server` on a data socket and an administrative
  socket in the test's process, as
  `tests/local-client-conformance/tests/over_ipc.rs` serves it, and
  the desktop's session code reaching it through
  `interweave-ipc-client`. The in-process binding does not count
  here: it is the Android half, and the desktop's difference from it
  is the two sockets. The cases are the gate's four: the publish made
  to fail and made to hold, at the first lease and at the re-lease
  after the served runtime is stopped and composed again on the same
  profile directory with the delta removed from the overlay in
  between. In each, that no lease is held is read on the runtime's
  side of the socket.
- **"Made to fail" is two cases on a real runtime.** Found by
  rust-ui-dev-02 on the served runtime (their REPLY 01a226d6-0091). A
  publish the runtime did not take is answered `BackendUnavailable`,
  which the note of 2026-11-26 already has as retried and read as
  reconnecting: no lease is taken at any attempt, the identity is
  shown still starting, and no notice is owed, the same call sent
  again being the whole recovery (`LOCAL-IPC.md`, the endpoint
  methods' errors). The gate's "the client says why" is the other
  case, an error the daemon answers: an overlay write that fails is
  answered `Internal`, the client refuses with its notice and nothing
  retries it on a timer. Both are owed over the two sockets, at the
  first lease and at the re-lease, beside the two hold cases. The
  client does not change, and a failed publish is not turned into the
  refusal after some number of attempts.
- **Not chosen.** A second daemon build with the hooks on and a switch
  that arms them: a binary that is not the shipped one proves no more
  about the shipped one than the same runtime behind the same server
  does, and it costs a build in CI and an arming surface that a
  guard alone keeps out of a release. Carrying the desktop half to
  the owner by name: not while a test can reach it.
- **Owed before the stage closes.** A helper that serves the hooked
  runtime on the two sockets (p2p-network-dev) and the cases on it
  (rust-ui-dev), on `main`: six, the two hold cases and the four fail
  cases of the "Made to fail" bullet. Until then the gate's desktop
  half stays unmet for these cases and the scripted port alone does
  not close the stage. (Met by the bullet below.)
- **Landed 2026-11-29 (#797, `main` 76485a042).** The helper is
  `tests/support/src/e2e/served.rs` (`ServedRuntime`, with its own
  tests in `tests/support/tests/served_runtime.rs`), and the cases are
  the six tests of `apps/human-desktop/tests/hiding_served.rs`: a
  publish not taken, a publish held and a failed overlay write, each
  at the first lease and at the re-lease after a restart, the lease
  read through `ServedRuntime::try_lease_held`. The desktop there is
  composed as its window composes it and run on its facade thread.
  What the file says it does not prove stands: a window, a screen
  reader, and the daemon program's own start and stop around the
  runtime. For these cases the gate's desktop half is met; what else
  holds gate (b) open is unchanged by this note.

**2026-12-02, the replacement of an identity: eight rulings before it
is built, and two pieces of the first identity's case owed.**
rust-ui-dev-02 mapped `design/2026-10-24-identity-key.md` §5 onto
`main` at 74ecb54c8 and found eight sentences the tree could not meet
as written (QUESTION 01a237a3-cc32, their j176); architect-cto ruled
each (REPLY 01a237a6-be74) and asked ux-designer for the design's
words (REQUEST 01a237a6-bfaa). The records are STATE.md's replacement
paragraph and ADR-0061 decision 7, both A 2026-12-02; this note says
what the batch builds and what it leaves.

- **A removal stopped after its rows is Remove's.** The record goes
  in the rows' transaction, before the administrative remove, so a
  replacement stopped there shows the old identity's unfinished
  Remove and no unfinished replacement. Not verified in a build as
  this note is written: that the page of a partly removed identity
  offers no Replace. If it does, that is the defect.
- **One mark, one write.** The record carries a mark that the list
  and the copy of contacts were written, set in their one
  transaction; the trust copy alone resumes peer by peer. It copies
  the peers both of the old identity's lists hold, in the inbound
  answer's order, both directions for each.
- **The copy keeps the per-peer bound, and says nothing.** A route
  that would take the new identity past 64 remote endpoints of one
  PeerId is skipped, the rest copied (ruled the same day, REPLY
  01a2380e-3c9e; STATE.md's replacement paragraph). A limit carried
  by name: the person is told of no skipped route, and the old
  identity's Remove then deletes the one row that held it.
- **The "may have left" arm is still not built.** Step 2 carries it
  from §29; this batch reads the two arms that have a record, a
  share recorded and an own-card row still pending. A card cancelled
  after an attempt that may have reached the remote is in no
  share-again list until the column exists. rust-ui-dev's, not
  assigned as this note is written.
- **Step 1 reads a failed endpoint list as Add does**, as empty, and
  sends the add; the add's answer decides.
- **The first identity on the desktop: Replace is held.** Replacing
  the first identity turns it off, and two things that needs are not
  in the tree: no act of the shared client core or of the desktop
  calls `set_endpoint_enabled` (the command-line client's admin verb
  does, and the admin budget forwards it), and a desktop whose first
  identity is
  off is refused its session at start (step 2 above, the explicit
  switch). (Both are in the tree since #830, on `main` at 587c92f95;
  the note of 2026-12-04 in the census below.) So j176 builds the added identity's replacement, and on
  the desktop the first identity whose key is lost keeps the
  design's part 1, `KeyNoNewKey` and no action. Most people hold one
  identity, so the held case is the common one. (Overtaken on the
  desktop by #838, on `main` at 3e37e22e3: the first identity is
  offered Replace there; the note of 2026-12-05 in the census below.
  On Android it still kept `KeyNoNewKey` and no action at that date;
  since #851 it is offered Replace there where its card has a name,
  which one made at onboarding has not, the note of 2026-12-06 (iii).)
- **Owed before this stage closes:** Turn off from the client, and a
  desktop start with the first identity off (the explicit switch),
  then the first identity's arm of the replacement on them.
  rust-ui-dev-02's after j176, on their word (REPLY 01a237a8-5434).
  The `human-client-ui.md` §13 bullet for the replacement is not met
  for the first identity on the desktop until they land, and holds
  exit gate (a) open as step 2 says. (The first two landed with #830,
  on `main` at 587c92f95; the note of 2026-12-04 in the census below.
  The first identity's arm of the replacement was still owed then;
  on the desktop it landed with #838, the note of 2026-12-05 below.)

**2026-12-02, the close census: the exit gate read against `main` at
74ecb54c8.** By architect-cto on the owner's word of that day, that
the next release is cut at this stage's close. Read, not run: each
clause was searched for its code and its tests by name, and "no test
found" below is a search's answer, which the lane named confirms or
corrects by naming the test. The stage does not close on this census:
it closes on the owner's approval, and each item below is built,
proved, or carried by the owner by name.

*Met as the gate asks, on the surfaces named.* The administrative
add, remove and set_advertise methods with their catalogue rows, their
four schemas `active` and their server tests
(`crates/transport/composition/tests/endpoint_set.rs` and its two
siblings). On the desktop: a session and a lease per identity, Create,
Make default, Remove and the switch
(`apps/human-desktop/tests/{adding,removing,switching,roster}.rs`,
`tests/desktop-e2e/tests/human_app/{adding,removing,identities}.rs`);
the assertion's fail and block cases (the note of 2026-11-29); a
contact never holding two routes of one PeerId
(`a_contact_holds_at_most_one_route_per_peer_id`); the add refused at
the bound on the daemon's side and shown as the limit in the model and
the view; an unconfigured endpoint's session refused
(`local_refusals_map_exactly`, as before the stage); an agent's or a
later authored entry held as no identity; Remove absent on the first
identity and on the default; the migration notice (2026-12-01). Four
notes above are overtaken and read from this date as history: the
desktop's switch is built (step 2's "not built as of 2026-11-24"; the
start with the first identity off is not, below); the command-line
client's create verb is built (569473587); Android reads the
overlay's added entries into its held list
(`crates/human/android-platform/tests/held.rs`); and the first
identity's seed is pinned on the embedded host
(`android-platform/tests/service.rs`, three cases).

*Not built.* Each holds gate (a) open through step 1, 2 or 3 or
through its `human-client-ui.md` §13 bullet.

- The replacement of an identity (step 2; rust-ui-dev-02's j176, no
  pull request; its design is #815), and after it the first
  identity's arm, which waits on the next item. (Overtaken on the
  desktop: an added identity's replacement landed with #819 after this
  census, and the first identity's by #838, on `main` at 3e37e22e3;
  the note of 2026-12-05 below, which says what stands on Android.)
- Turn off from a graphical client, the state that lists an identity
  as off, and a desktop start with the first identity off and an
  added one on. The command-line client's `identities disable` turns
  off the one identity a profile holds and exits 0: "offered only
  while another identity is enabled" is held by nothing.
  (Overtaken on the desktop and the command line by #830, on `main`
  at 587c92f95; Turn off on Android stood as not built as that mark
  was written, and from #836 a person reached it there, untested;
  the note of 2026-12-04 below. Tested from #849, over the embedded
  host and on one phone; the note of 2026-12-06 (ii) below.)
- Move of a route between two contacts, on every surface, and the
  route-delete control in the view (the store, the model and the
  command line have the delete).
  (Overtaken in part by #867, rust-ui-dev-02's j225: the route-delete
  control in the view on the desktop, and Move in the store, the
  model, the facade and the command line. Move in the window stands
  as not built, and nothing of either was run on Android; the note of
  2026-12-08 below. Move in the desktop's window was built after it,
  with its picker and its confirmation; on Android it stood as not
  built; the note of 2026-12-09 below.)
- Rename of an identity, on every surface.
  (Overtaken on the command line by #841, on `main` at 70e15d6ce:
  `identities rename` names its identity and writes its alias, then
  its card's name; `a_renamed_or_unchanged_alias_is_followed_by_the_card`,
  a unit case over a scripted admin port, and
  `each_rename_ending_prints_its_token_and_exits_by_its_class`, a unit
  case over a table of endings with no port behind it, both in
  `apps/human-cli/src/identities_tests.rs`, and no case found that
  runs the verb against a daemon. #841's description says the
  desktop's rename is its card editor, built before it; that and
  Android are not read for this mark.)
- On Android: the Add screen, Remove, and the endpoint count from
  the list (#811 is step 3's pull request, open; what of these it
  holds is rust-ui-dev-01's to say).
  (Overtaken: the Add screen and the switch by #811, on `main` from
  2026-12-03 at 2aa009187, by its own record its Create cases
  passed on both phones and its switch case ran on neither; Remove,
  Make default, the roster's cleaning and the count from the list
  by #836, on `main` from 2026-12-04 at bf4a5a28b, built and tested
  on the host and by its own record run on no phone as it merged.
  The note of 2026-11-28 above has the count's tests. From #840,
  Remove's key half and Make default's first half ran on one phone,
  the note of 2026-12-05 (ii) below.)
- A notification that names its identity, the lock screen's one
  entry, and the opening that switches or opens the switcher: the
  model has them (`ui-model/src/identities.rs`) and no program calls
  it. The desktop posts no notification; Android posts one count
  that names nothing and opens the app as it was.
  (Overtaken on Android by #836, on `main` from 2026-12-04 at
  bf4a5a28b:
  a notification per identity with news, one public summary as the
  lock screen's entry, and the opening that switches or opens the
  switcher, to `design/2026-11-04-identities.md` §9 as ruled on
  #831. By that pull request's own record none of it had run on a
  phone as it merged and the notice relay in the Android program
  has no host test, so acceptance 16 and 17 stand unproved on a
  device. From #840 their posted records and the opening ran on one
  phone, the lock screen's draw on none: the note of 2026-12-05 (ii)
  below.)
- The command-line client: card set, card share, Accept, route
  delete and trust run as the first identity alone, `--endpoint`
  being taken by `send` and `listen`; no verb renames or moves; and
  an acting command that names no identity with two held is not
  refused (§13). "Every action of steps 1–3 from a shell with no
  display" is not met.
  (Overtaken in part. By #841, on `main` at 70e15d6ce, a verb
  renames: `identities rename`, which names its identity, the mark
  under the rename bullet above. By #844, on `main` at 62b658961,
  the three channel verbs take `--endpoint` and are refused where
  they name no identity with two held. No verb moves a route, and
  card set, card share, Accept, route delete and trust stand as this
  bullet says. The note of 2026-12-06 below. A verb moved a route
  from #867, the note of 2026-12-08. On rust-ui-dev-02's #871, a
  draft as this mark was written, every verb that acts as one
  identity takes `--endpoint`, card set, card share, the proposals'
  Accept, route delete and trust among them, and is refused with
  exit 2 where two are held and none is named; the note of
  2026-12-10 below, which says what was read and that nothing
  was run.)
- The card that may have left this device (step 2, carried from
  §29): no column, not assigned.
- `labels.rs` still says the 64 endpoints are counted "for all its
  identities and contacts together"; the store counts per identity.
  (Overtaken before 2026-12-09: those words are in no file under
  `crates/` or `apps/` on `main` at 13aea73e7.)

*Built, and no test found that proves the gate's clause.*

- `source_endpoint` measured at the counterparty with one client
  holding two identities: every test found has one sending identity,
  or reads the sender's side. The same for a share, an Accept and a
  new conversation run under the identity in front.
  (Overtaken on the desktop for a message, on #871: a case reads it
  at the counterparty for each of two identities of one client. No
  case found for a share, an Accept or a new conversation; the note
  of 2026-12-10 below.)
- The proposal consulting no other identity's contacts; and the
  whole case of a message reaching B from a route only A holds, its
  title and B's Accept leaving A's contact unchanged.
  (Overtaken on the desktop for the message and its title, on #871.
  The proposal, and B's Accept leaving A's contact unchanged, stand
  as this bullet says; the note of 2026-12-10 below.)
- A trusted peer's directory query listing no identity, against a
  real runtime: the one test is over the fake.
- Trust per identity at the route: `no_route` at the sender for B's
  endpoint while A's delivers (§13).
  (Overtaken on the desktop, on #871; the note of 2026-12-10
  below.)
- The composed-profile check passing with the authored entry
  disabled.
- After a discard of the store with two or more identities held,
  each still held and named by its label.
  (Overtaken on the desktop, on #871; the note of 2026-12-10
  below.)
- On Android: the assertion's failed overlay write and its three
  re-lease cases, and a lease read on the runtime's side during the
  hold (`tests/android-e2e/tests/advertise_assertion.rs` has the two
  first-lease cases); the delta on an existing profile.
  (Overtaken by #836, which carried p2p-network-dev-01's fe17f143c
  to `main`: that file holds seven cases, a publish not taken, a
  publish held and a failed overlay write, each at the first lease
  and at the re-lease after a restart, the held ones reading the
  lease on the runtime's side during the hold, and
  `the_delta_on_an_existing_profile_turns_human_off_in_the_overlay_and_leaves_config_yaml`.
  They run on Linux against the real embedded host behind the
  file's stand-in, with neither the Android Service nor a phone in
  the path.)
- On the desktop: the authored `human` unadvertised after
  provisioning; the bound's refusal through a client against a
  daemon (the note of 2026-11-28 says the same).
- Remove: the e2e case seeds one pending row; no test reads from a
  counterparty that a pending message is attempted no further; the
  command line's confirmation does not say what counterparties keep.
  (Overtaken for its first clause on the desktop, on #871: a case
  seeds every kind of row under both identities. The other two
  clauses stand; the note of 2026-12-10 below.)
- No end-to-end case drives a switch, on either platform.
  (On Android #811 added one,
  `tests/android-e2e/tests/identity_add.rs`
  `the_switch_to_the_added_identity_and_back_is_taken_on_every_acting_screen`,
  a device case that by #811's own record ran on neither phone as
  it merged; no desktop case is found still. A desktop case was in
  the tree when that was written, for channels alone:
  `a_join_under_b_is_bs_alone_and_b_joins_it_again_after_a_restart`,
  `tests/desktop-e2e/tests/human_app/channels.rs`, switches to the
  first identity in the window. On #871 a case switches to the added
  identity and back and reads each one's Chats list and Contacts;
  the note of 2026-12-10 below.)

*The lanes' answers, the same day.* Each confirmed the reading for
its surface (rust-ui-dev-01's REPLY 01a2381d-23ef, p2p-network-dev-02's
01a2381f-2e1f, rust-ui-dev-02's 01a23827-363c), with these changes.
The authored `human` unadvertised on the desktop is covered against
the shipped daemon (`an_added_identity_is_leased_unadvertised_beside_the_first`).
Two identities each joined to one channel is no missing test: only
the first identity's session joins the profile's channels (the ruling
of 2026-11-25, `the_first_identity_alone_joins_the_channels`), so the
§13 bullet's first clause has no path in a client until a
per-identity join exists, which no step of this section names; its
store half and its not-joined half are tested. (Overtaken on the
desktop and the command line by #841 and #844, the note of 2026-12-06
below: the join per identity is built there and the bullet's first
clause has a path and a case; the test named here is no longer in the
tree, its place taken by
`each_identity_joins_its_rows_and_the_first_the_configurations_too`,
`crates/human/app-core/tests/roster.rs`.) Taken: by
p2p-network-dev-02 the trusted querier on the served runtime and the
composition case with the authored entry disabled and an added one
enabled; by rust-ui-dev-02, after the replacement, Turn off with the
command line's guard, then one desktop end-to-end harness holding two
identities in one client for the counterparty, B-from-A's-route,
`no_route` and switch cases, then the bound and the discard, then the
command line's identity selection; by rust-ui-dev-01, #811 for the
Add screen and a switch on a device, then Remove and the count from
the list. Assigned to no one as this note is written: Turn off on
Android, the assertion's four missing Android cases, and the delta on
an existing Android profile. Held for the owner's word on whether
each is carried by name: Move of a route, rename, the notification
clauses, and the per-identity join.

**2026-12-03, the owner's word on the four held items: "Build".**
Asked which of the four the census held is carried by name, the owner
answered with that word: Move of a route between two contacts with the
route-delete control in the view, the rename of an identity, the
notification clauses, and the join of a channel per identity are each
built before this stage closes, and none is carried. The hold the
census put on them is lifted from this date. Move, the rename and the
notifications have their place and their design (the rename in step 1
above, Move in step 2, the notifications in exit gate (b) and
`human-client-ui.md` §13, named by no step's text;
`design/2026-11-04-identities.md`, its §9 for the notifications, which
specifies none for the desktop: the census's "the desktop posts no
notification" is the design as it stands and owes no build). The
join had neither, and takes these: its rule is STATE.md's paragraph of
this date (an identity's joined channels: a content-free row per
identity and channel, Join and Leave as acts of the identity in front,
the first identity's `channels.desired` joins unchanged), its
criterion is the bullet added to `human-client-ui.md` §13 beside the
two-identity channel bullet, which it makes reachable, and it is built
under step 2 for the store, the model, the desktop and the command
line and under step 3 for Android, after ux-designer places the two
controls. Both bullets are criteria of step 4 and so of exit gate (a).
Not decided here and the design's to propose: where Join and Leave
stand on each platform, and what a refused join at a session's open
looks like. The three items the census left with no one (Turn off on
Android, the assertion's four missing Android cases, the delta on an
existing Android profile) go to rust-ui-dev-01 with this note.
Two lines of the census's "no test found" list were overtaken before
this note was written, by #818 (p2p-network-dev-02's, on `main` at
3fd04b0ec, after the census's reading at 74ecb54c8): a trusted peer's
directory query against a real runtime
(`tests/support/tests/served_runtime.rs`, four cases, the querier a
composed runtime over loopback TCP), and the composed profile holding
with the authored entry disabled beside an added one
(`crates/transport/embedded/tests/host.rs`,
`the_first_identity_is_turned_off_beside_an_added_one`, on the
embedded host). Read here, not run by this note's writer.

**2026-12-03 (ii), the join's rule after its first readers.** Settled
the same day, on the owner's word to settle the points #820's last
review left open, and on two questions from the lanes (rust-ui-dev-02's
QUESTION 01a23965-5e8a, ux-designer-01's REPLY 01a23972-127f on
`design/2026-12-03-channel-join-leave.md`, a file on their #815's
branch and not on `main` as this note is written), each in STATE.md's
paragraph under A 2026-12-03 (ii): the bound with a name of its own is
the identity's 64 rows, and a session's refusal has one text that
names no cause, the session answering a full subscription table and
load with one error, so no transport change is asked of this stage; a
join whose answer is lost is ended and refused; no undo for the posts
a Leave cancels; the configuration is read at the client's start, as
the build reads it; a first identity's Join of a configured channel
keeps no row and its answer says whose the channel is; and the
replacement's confirmation says, where the old identity holds a
stored join, that the new identity joins none of the old one's
channels, a clause built with the join and not with the replacement,
and, where the first identity is the one replaced and the
configuration names a channel, that the configuration joins those
channels for no identity afterwards, an identity holding one only by a
Join of its own, a clause built with the first identity's replacement
(on the desktop by #838, the note of 2026-12-05 below).

**2026-12-03 (iii), a replaced first identity may be turned on again.**
The point the review of the note above left open, ruled the same day on
the owner's word to rule it (ADR-0067 decision 5, A 2026-12-03, whose
history note has the reasons): the first identity, turned off by its
replacement, is offered Turn on as any identity that is off, and that
takes back nothing of the replacement. Turned on, it holds its lease,
sends and receives, and joins the configuration's channels again; the
new identity keeps the default and what the replacement gave it; no
second replacement of the first identity is offered while the new one
exists. So the clause of the note above reads, in STATE.md and in
`human-client-ui.md` §13, "for no identity while the first identity is
off", where that note says "afterwards". Built with the first
identity's replacement, which waits on Turn off and on a desktop start
with the first identity off (rust-ui-dev-02, the census above; both
landed with #830, the note of 2026-12-04 below; the replacement
itself, with this clause, on the desktop by #838, the note of
2026-12-05 below); the
design's confirmation string and its acceptance are ux-designer's.
Added on the review of this note's change: the replaces record takes
a second mark for the first identity, set once the turning off is
answered, so that a finished replacement turned on again is told from
one stopped before its last step and is not offered Finish replacing
(STATE.md's replacement paragraph); the mark is the store's, built
with the first identity's replacement (the column `turned_off` at
schema v17, the note of 2026-12-05 below). While the mark is unset the
first identity is offered no Turn on, finishing coming first (the
decision's body and its history note, which says how this differs
from the option rejected there and what it costs).
Ruled with it, on ux-designer-01's question of the same day
(01a23a79-3678; STATE.md's joined-channels paragraph, A 2026-12-03
(iv), and `human-client-ui.md` §13): where the replaced identity's
stored joins cannot be read as the confirmation opens, the
confirmation says nothing of them and the replacement is not refused,
as the unread pending cards were ruled.

**2026-12-03 (iv), the fifth release is `v0.5.0`: the pre-cut record,
a draft.** The owner's word of 2026-12-02, in session: the next
release is cut at this stage's close. This note is written before the
close and before any version commit, so that what the release breaks
is on record while the lanes build; it is completed, not replaced,
when the stage closes. Read by architect-cto on `v0.4.0..9ad466662`
(`main` that day; 1,969 commits, 355 of them merges), a diff of the
public surfaces and not a line audit; nothing was run for it.

*The number.* A MINOR by ADR-0065 decision 3, as every release before
`1.0.0`, whose notes name each change below as breaking (decision 4).
Nothing here is additive beside `v0.4.0`: ADR-0067 is a clean break by
the owner's direction, taken because the one installed base is the
fleet's, updated together.

*What breaks for a `v0.4.0` install.*

- **The wire, direct.** `main` speaks `/interweave/direct/3.0.0`
  where `v0.4.0` speaks `2.0.0`, and a `v0.4.0` node and a `v0.5.0`
  node exchange no direct message on any route: the stream is refused
  at negotiation both ways
  (`tests/interoperability/tests/upgrade_matrix_direct.rs`,
  `direct_2_0_0_is_refused_both_ways_beside_a_3_0_0_control`;
  p2p-network-dev-02's reading, REPLY 01a2381f-2e1f).
- **The wire, endpoint directory.** `/interweave/endpoints/2.0.0`
  where `v0.4.0` has `1.0.0`.
- **Every EndpointId.** An endpoint's id is derived from its own key
  (ADR-0067); the labels `v0.4.0` used (`human`, `claude`) name
  nothing on the wire. A peer's stored route to a label is rebound
  only where a key was recorded for it (below).
- **Local IPC.** Major 3, minor 0, where `v0.4.0` negotiates 2.13
  (`crates/api/ipc-protocol/src/version.rs`); the transport contract
  version is `"3.0"`. A `v0.4.0` client program is refused by a
  `v0.5.0` daemon as an unsupported major and the reverse, so the
  archive's programs are updated together, the bridge's plugin
  included.
- **The profile.** A configured endpoint names its sealed key file;
  a start on a `v0.4.0` entry by id is refused, naming
  `transportctl endpoint adopt`, which the person or the deployment
  runs once. No program rewrites `config.yaml`. On Android the
  document is the app's own and the app replaces it itself (ADR-0067,
  A 2026-11-19 and A 2026-11-21); what an updated phone then shows
  was not read for this draft and is the post-cut run's to measure.
- **The human store.** Schema 16 where `v0.4.0` wrote 13
  (`crates/human/store/src/schema.rs`). The migration to 14 is the
  one exception to ADR-0044's durable states: a conversation whose
  remote endpoint recorded no key is discarded with its unread and
  kept rows, every pending row and every unread card proposal goes,
  and the client says once how many (STATE.md §Migrations;
  `release.rs`,
  `an_upgrade_reads_the_previous_builds_artefacts_and_counts_what_v14_discards`).
  A `v0.4.0` build refuses a store written at 16, so there is no way
  back to it on the same store.
- **Contracts and vectors.** `fixtures/direct-v2` and `fixtures/ipc-v2`
  are `direct-v3` and `ipc-v3`; under `architecture/contracts/schemas/`
  8 files were added and 29 changed.

*What the notes say first:* a `v0.4.0` node and a `v0.5.0` node
exchange no direct message and no endpoint-directory query, so the
nodes of one deployment are updated together; and the update discards
the messages and proposals named above. The notes say nothing of
broadcast between the two until it is measured (below).

*Not verified by this draft:* the published `v0.4.0` binary against
`main`, on direct or on broadcast (`tools/ci/previous-builds.txt`
holds one build, of Stage 13, and no published release); whether
broadcast between the two versions still passes; the 12 files changed
under the other fixture directories; the profile-format marker; and
`crates/api/discovery-api`'s two test strings that still spell
`direct/2.0.0`, which read as test data. (The schema figure above is
overtaken, 18 where this draft says 16, and this count of strings is
corrected: the note of 2026-12-11 (iv) below.)

*Owed before the cut, in order:* the stage's close, the owner's, on
the census re-read once the lanes' builds are on `main`; the version
commit, p2p-network-dev's, from a green `main` (workspace 0.4.0 to
0.5.0, the APK's `versionCode` 4 to 5); this record completed with
what landed between this reading and that commit; the tag, the
owner's act by hand under ADR-0066. Owed with the version commit and
asked of p2p-network-dev then: whether a `v0.4.0` node and a `main`
node still exchange a broadcast, measured or read from a test, so
that the notes say one or the other. *Owed after it:* the page read
against its checksums and signatures, as for `v0.4.0`; and the
Android update in place from the published `v0.4.0` to the published
`v0.5.0` on the test phone, which needs the published APK (the ruling
of 2026-11-08) and is the first update to cross the store's break on
a phone: the same PeerId, the first identity's derived id, and the
migration notice with its count.

*Carried from before, unchanged:* C-06, the rendered relayed-path
indicator (rust-ui-dev-01); the migration notice on a phone, its
screen-reader order and its two hooked desktop cases. *No longer
owed:* the host Validate rows against `v0.4.0`'s archive, run by
rust-ui-dev-02 on 2026-11-24, 7 passed and 2 ignored
(`packaging/linux/evidence/2026-11-24-v0.4.0-release-rows.md`, whose
limits stand as that record names them).

**2026-12-04, Turn off is built on the desktop and the command line.**
#830 (rust-ui-dev-02's, on `main` at 587c92f95) overtakes the census's
second "Not built" bullet on the desktop and the command line, where
it reads from this date as history; on Android it stood as this note
was written (#836, the same day, changed that: the last paragraph
below). With it go
the first two items of the "Owed before this stage closes" line in the
note on the replacement (Turn off from the client, and a desktop start
with the first identity off), that note's sentence that no act of the
shared client core or of the desktop calls `set_endpoint_enabled`
(`crates/human/transport-client/src/admin_call.rs` does), and the
clause of the note of 2026-12-03 (iii) that the first identity's
replacement waits on them. As the census was read, the command-line
client's `identities disable` turned off the one identity a profile
held and exited 0, and no graphical client turned an identity off.
Read by architect-cto on `main` at 587c92f95, each test found by name:

- Turn off and Turn on from the desktop, end to end over the shipped
  daemon (`tests/desktop-e2e/tests/human_app/turning_off.rs`,
  `turn_off_the_first_identity_once_another_is_on`): the added
  identity made the default, the first turned off, listed by the
  daemon as disabled and unleased, the same after the daemon's
  restart, and
  Turn on restoring it; headless,
  `turn_off_and_turn_on_through_the_window`
  (`apps/human-desktop/tests/removing.rs`).
- The state that lists an identity as off
  (`an_identity_that_is_off_is_listed_as_off_and_cannot_send` and
  `turn_on_is_offered_on_any_identity_that_is_off`, both in
  `crates/human/ui-model/src/identity_default.rs`).
- The desktop start with the first identity off and an added one on
  (`a_desk_starts_with_the_first_identity_off_and_an_added_one_on`,
  `apps/human-desktop/tests/removing.rs`), headless. The end-to-end
  case above restarts the daemon and not the desktop: it shows a
  running desktop kept across that restart with the first identity
  off, and no desktop process started in that state against the
  shipped daemon. Step 2's sentence that a desktop in that state is
  refused its session at start reads as history with it, for a
  desktop that holds an added identity that is on: the added one
  comes in front, or, where the store last had the first in front,
  the first stays in front, refused its lease, and no refusal is the
  session's notice (the same case, its second desk). A pointer
  stands at step 2 from this date.
- The command line's guard
  (`disable_is_refused_on_the_default_and_where_no_other_identity_stays_on`,
  `apps/human-cli/src/admin.rs`); against the daemon, the refusal on
  the one identity in `every_batch_one_verb_against_two_daemons` and
  the success in
  `identities_disable_turns_the_first_off_once_another_is_the_default`
  (`tests/desktop-e2e/tests/human_cli.rs`).

*Not proved by these:* a desktop start with the first identity off
against the shipped daemon, end to end (above); and a desktop that
holds one identity, turned off over the administrative connection,
which no case here starts: Turn on is offered with two or more held
(`turn_on_is_offered_on_any_identity_that_is_off`), so step 2's
`transportctl endpoints enable <id>` is read as still that person's
way back until a case shows otherwise. *Carried from #830's reviews:*
the rule is
judged on the list one call read, so two changes made at once from
two clients are not serialised and can still leave no identity on;
an identity turned on by another client before the desktop's first
list answers stays refused; the roster's Remove guard does not check
a Make default or a Turn that is running (the view serialises them;
older than #830); the new command-line case opens its administrative
ports without a retry. The command line
turning off an added identity that is not the default while another
stays on is the rule, not a gap. *Still not built of the bullet's
subject:* the first identity's arm of the replacement, which no
longer waits on Turn off and is rust-ui-dev-02's next (built on the
desktop by #838, the note of 2026-12-05 below). As this note
was written Turn off on Android was not built either
(rust-ui-dev-01, the note of 2026-12-03).

*Turn off on Android, from #836 (on `main` from 2026-12-04 at
bf4a5a28b): a person reaches it, and nothing on Android tests it.*
Read, not run, by a blind review of #837 and confirmed by
rust-ui-dev-01 (REPLY 01a243cb-40f6): #836 turned identity changes
on in the Android program for Remove and Make default (7841bd2bc),
and the shared model, view and roster that #830 gave Turn off and
Turn on are the ones Android draws and runs, with no gate on the
act's kind between the view side, the hub, the facade and the
roster. So once Make default has moved the default to an added
identity, the first identity's page offers Turn off, and an identity
listed off offers Turn on. Owed for it on Android, taken by
rust-ui-dev-01 in j359: a test of the act crossing the hub to the
roster, the run on both phones of Turn off, Turn on and a start
with the first identity off, and the comments in the Android
crates that name Remove and Make default alone (two by that reply;
a review of #837 found eight at bf4a5a28b, in `view_side.rs` and
`hub.rs` of `crates/human/android-platform` and in
`apps/human-android/src/activity.rs`). Until then gate (b)'s "the
first identity turned off and never removed, listed as off" clause
is unproved on Android, and built there by inheritance, not by a
decision of that surface.
(Overtaken by #849 on one phone; the note of 2026-12-06 (ii) below.)

**2026-12-05, the first identity's replacement is built on the
desktop.** #838 (rust-ui-dev-02's j205, on `main` at 3e37e22e3)
overtakes the last item of the "Owed before this stage closes" line in
the note of 2026-12-02 on the replacement, that note's bullet "The
first identity on the desktop: Replace is held", the first "Not
built" bullet of the close census of 2026-12-02, step 2's sentence
that such an identity shows `KeyNoNewKey` until the act lands, the
"built with the first identity's replacement" clauses of the notes of
2026-12-03 (ii) and (iii), and the "Still not built" line of the note
of 2026-12-04; each reads as history from this date, for the desktop,
and carries a pointer here. The records are STATE.md's replacement
paragraph (A 2026-12-04, A 2026-12-04 (ii), A 2026-12-05 and
A 2026-12-05 (ii)) and ADR-0067 decision 5 (A 2026-12-04); this note
says what was built, what was ruled while it was built, and what it
leaves. Read by architect-cto on `main` at 3e37e22e3, each test found
by name and none run by this note's writer.

- **What a person gets.** The first identity's page offers Replace,
  where it is the one identity held as well. The replacement's last
  step turns the first identity off and removes nothing; its page then
  says which identity replaced it and offers Turn on, and no Replace
  and no Finish. End to end over the shipped daemon:
  `replacing_the_first_identity_turns_it_off_and_turn_on_brings_it_back`
  (`tests/desktop-e2e/tests/human_app/replacing_first.rs`); headless,
  `replacing_the_first_identity_alone_turns_it_off_and_switches_to_the_new_one`
  and `a_desk_opened_after_it_shows_replaced_by_and_offers_turn_on`
  (`apps/human-desktop/tests/replacing.rs`).
- **The second mark is the store's column `turned_off`, schema v17.**
  The mark the note of 2026-12-03 (iii) asked for: a column of every
  replaces row, written unset by the migration and set by one call,
  once the turning off is answered
  (`crates/human/store/tests/replacement.rs`:
  `a_v16_store_gains_the_second_mark_unset_and_keeps_its_records`,
  `the_second_mark_holds_zero_or_one_and_nothing_else`,
  `a_v16_store_read_only_reads_the_second_mark_unset`,
  `the_second_mark_is_set_by_its_call_alone`). The engine's side, in
  `crates/human/app-core/tests/replacing.rs`:
  `replacing_the_first_turns_it_off_marks_and_keeps_the_record`,
  `finish_of_the_first_by_its_three_cases` (STATE.md's three: found on
  and marked, found on and unmarked, found off and unmarked),
  `no_turn_on_of_the_first_while_its_record_is_unmarked`, and the
  process ended between the turning off and the mark,
  `a_cut_after_each_point_leaves_what_the_next_start_reads`. The
  pre-cut record of 2026-12-03 (iv) says schema 16 for the human
  store. At #838's merge (3e37e22e3) `main` wrote 17. It writes 18
  since #841 (10660b11c, an identity's joined channels), so a release
  cut from `main` as this note lands writes 18, and a build that writes
  16 refuses a v17 or a v18 store as it refuses any newer one.
- **Six questions ruled before the engine was written (2026-12-04).**
  rust-ui-dev-02 read STATE.md's second-mark sentences against what
  they were about to build and found six places the text could not be
  met (REPLY 01a23fd1-7f27); each is in the records above and none is
  restated here. What they change for a reader of the earlier notes:
  the new identity takes the default only where the first identity
  holds it when that step runs
  (`a_third_identity_stays_the_default_and_the_first_is_still_turned_off`),
  where the note of 2026-12-03 (iii) says the new identity "keeps the
  default" it means whatever default it has; a finished replacement
  whose new identity was removed outside the client is settled as any
  record is, and where the add is refused the record is discarded and
  the first identity is offered Replace again, told of no failure
  (`a_marked_record_whose_new_identity_is_gone_is_discarded_and_offered`);
  a settle copies no trust; the new identity of a finished record may
  itself be replaced, so "no second replacement" in that note holds
  for the first identity and for the new identity of an unfinished
  record alone; and an unset mark is not always an offer to finish.
- **Two more, on its reviews (2026-12-05).** A record naming the first
  identity whose new identity the list lacks is owed a settle at any
  moment the client reads the endpoint list, an added identity's
  record keeping its two moments; and that stops once a settle has
  ended with the record kept, until the lack ends (the add answered,
  a press, or a list that holds the identity), so that an add nobody
  asked for is sent once for each lack and not after every Turn or
  Make default
  (`a_kept_settle_of_the_first_is_not_owed_again_by_a_list_this_run`,
  `a_kept_record_is_owed_again_once_its_lack_ended`,
  `a_list_that_holds_the_new_identity_ends_the_lack_whatever_the_store`).
  The page of a kept record says the answer is not known and offers
  Replace as the re-check
  (`a_marked_settle_not_known_is_replaced_by_unknown_and_replace_settles_it`).
- **Steps 4 and 5 refuse every other change, for an added identity's
  replacement too.** While a replacement waits on its change of the
  default (step 4) or on the first identity's turning off (step 5), a
  Make default and a Turn on or off are refused for every identity,
  one change at a time; a Turn of an identity the running replacement
  names is refused at every step
  (`a_turn_or_make_default_is_refused_while_the_first_is_turned_off`,
  which asks during step 5 and step 1; no case was found that asks a
  Make default or a Turn while step 4 waits). This is new behaviour of
  the added identity's replacement. #838 changed two more things of it: the
  confirmation's first line no longer says that messages sent to the
  old identity stop reaching the person (a first identity turned on
  again receives them; each case's own line says it, the Remove list
  for an added identity and the turning off for the first), and the
  new identity of a record kept with its add not known says so on its
  page and is offered no Replace
  (`the_new_identity_of_a_not_known_record_says_so_and_offers_no_replace`,
  `crates/human/ui-model/src/identity_replace.rs`). A
  Replace is not refused because a Turn runs: the first identity's
  then ends unfinished at step 5
  (`a_replace_is_taken_up_while_a_turn_runs`,
  `a_replace_of_the_first_while_its_turn_waits_ends_unfinished_at_step_five`;
  all three cases in `crates/human/app-core/tests/replacing.rs`).
- **A root says whether it replaces the first identity, and only the
  desktop does.** The roster refuses the first identity's Replace
  unless its composition root asked for it, and the model offers none
  unless told (`a_root_that_does_not_replace_the_first_offers_it_no_replace`,
  `crates/human/ui-model/src/identity_replace.rs`). Android's root
  asks for neither, so on Android the first identity whose key is lost
  keeps `KeyNoNewKey` and no action, by that switch and not by a gap.
  (Overtaken by #851: Android's root asks for it too; the note of
  2026-12-06 (iii) below.)
- **The confirmation's two channel clauses.** The one for the
  configuration's channels (the note of 2026-12-03 (ii), as (iii)
  reworded it) is built with this change
  (`the_first_identitys_dialog_says_desired_only_with_channels`, the
  same file). The one for the old identity's stored joins was not in
  the tree at #838's merge. Since #841 it is in the model
  (`Identities::replace_count_joined`, label `KeyReplaceChannels`,
  `the_replace_dialog_names_channels_only_where_a_join_was_read` in
  `crates/human/ui-model/src/identity_replace.rs`) and passed by no
  root: `crates/human/app-core/src/model_side.rs` calls
  `replace_count`, which gives the model no answer about joins, so no
  person sees the line. (Overtaken on the desktop by #844, on `main`
  at 62b658961, where the roster reads the old identity's joins and
  the root passes the answer; the note of 2026-12-06 below.)

*Not proved by these,* by #838's own account and found in no test
here: a turning off that is refused or lost, end to end (the engine's
`a_turning_off_refused_or_not_known_leaves_it_unfinished_and_unmarked`
is its one case); the first identity turned off and on from outside
the app between two runs of it; and anything on Android or with a
screen reader, the end-to-end case driving the desktop's accessibility
tree and no reader. *Carried from #838's reviews:* a re-check the
person did not start closes a dialog open on an identity and asks for
no focus, where focus goes being the design's to say; a new identity a
list shows after a kept re-check is not held by the roster until the
next start, the page naming it all the same; a Finish that ends with
the new key missing and was never drawn as running moves no focus
(older than #838). *Still owed before this stage closes:* the
replacement on Android (the design's §5 offers it there once Add and
Remove are built in the Android app, which they are since #811 and
#836, and on the first identity once Turn off and a start with the
first identity off are built there too). The first identity is
offered none there, by the switch above. *An added identity's Replace
reaches a person on Android, and no test on Android drives one,* as
Turn off did in the note of 2026-12-04 (one case there takes a
replacement's result as told and drives no act:
`a_replaced_identitys_count_goes_with_the_held_list`,
`crates/human/android-platform/src/hub.rs`, the notice counts): read, not run, by
rust-ui-dev-01 (REPLY 01a2451d-f364) and by this note's writer on
`main` at 3e37e22e3. The model offers Replace on an added identity
whose key cannot be used wherever identity changes are on
(`offers_replace`, `crates/human/ui-model/src/identities.rs`), which
#836 turned on in the Android program; the Android service reports
key problems; the hub and the facade pass every identity act with no
gate on its kind; and Android's roster holds the add factory the
replacement's first step asks for. So #838's description, that the
replacement is refused on Android, holds of the first identity alone.
Not traced by either reader: that the dialog and the progress pages
are drawn on Android, and what a replacement stopped by the service's
end leaves there. Asked of rust-ui-dev-01 with this note, after their
j359: the test of the act crossing the hub to the roster and the run
on a phone for an added identity, then the first identity's
replacement there on Turn off and a start with the first identity off.
Until then the §13 replacement bullet is met on the desktop alone, and
built on Android for an added identity by inheritance, not by a
decision of that surface. (Overtaken by #851, on `main` at ea0d61dbc:
both replacements are tested on Android and run on one phone; the
note of 2026-12-06 (iii) below.) Also owed: the
refused-replacement notice and the stored-joins clause, which
ux-designer's open questions hold (the clause is built on the desktop
since #844, under a placeholder text, the note of 2026-12-06 below;
the notice stands as owed); and the design's own text, which
`main` holds at an earlier state than the one #838 was built against
(#835, open as this note is written), so that until it merges a
reader of `design/2026-10-24-identity-key.md` §5 on `main` does not
find what the build draws.
(#835 is on `main` since, at 7fb4413b3, the note of 2026-12-07 below;
whether its text is the state #838 was built against was not compared
for this pointer.)

**2026-12-05 (ii), step 3 on Android: the device cases ran on one
phone, the A40.** #840 (rust-ui-dev-01's j353, on `main` at
5589faaf7) overtakes, for that phone, two clauses of the "Overtaken"
marks under the close census's "Not built" bullets: that Remove and
Make default ran on no phone, and that acceptance 16 and 17 of
`design/2026-11-04-identities.md` stood unproved on a device. Both are
marked in place.

*What ran, by #840's own record:* nine cases of
`tests/android-e2e/tests/identity_change.rs` passed on the Samsung A40
(API 30, One UI) with the debug APK built at f48e59769, each
`#[ignore]`d on a host and run by hand. That record names the APK's
commit and not the cases'. They are read here as no later than the
head #840 opened at (6a97eada5, the app's code the same as at
f48e59769, the nine names as that record gives them), not as `main`
holds them: what its reviews changed afterwards is the paragraph
after the next. Acceptance 13's key half:
the key file, the overlay entry and the Keystore alias gone across a
restart
(`a_remove_on_the_phone_deletes_the_key_file_the_overlay_entry_and_the_keystore_alias`).
Acceptance 14a's first half: the default written and the button gone
(`make_default_on_the_phone_writes_the_default_and_takes_the_button_away`).
Acceptance 16 in part (its clauses no case asserts are under "Not
run" below), as posted records and as the opening: one secret
notification per identity, each with a sub-text, under one public
summary that holds no count and no name (that the sub-text is the
identity's name is not read on the phone: it is the plan's host tests,
`news_in_both_of_two_posts_two_hidden_notifications_and_a_summary` in
`crates/human/android-platform/src/notice_plan.rs` and
`the_plan_names_the_identities_the_facade_told` in `hub.rs` beside
it, and no test covers the step from the plan to the notification);
the window taking focus with the first identity in front clearing its
notification and leaving the other's, more news to the other raising
its count on its one notification, and a switch to it clearing its
notification and the summary (all three in the first case named
below); news to the other with the first in front again after a
switch back, read as three notifications posted, the shade holding
focus as the news arrives (the opening case, the third);
the last one dismissed taking the summary;
a notification opening its identity and the collapsed group opening
the switcher
(`each_identity_with_news_has_its_own_secret_notification_under_one_public_summary`,
`a_dismissed_last_notification_takes_the_summary_with_it`,
`opening_a_notification_from_the_shade_opens_the_identity_or_the_switcher`).
Acceptance 17, as posted records
(`with_one_identity_held_its_notification_names_none_under_the_same_summary`).
And three of the notice relay
(`a_post_that_does_not_alert_stays_silent_across_a_service_stop_and_start`,
`an_arrival_while_the_service_is_recreated_alerts_once`,
`several_identities_posting_at_once_shed_no_update`).

*What the run found, fixed in #840:* with three identities' news at
once the system shed an update and that identity's notification kept
an old count. The relay in `NetworkService.kt` was changed at
f48e59769 to wait after each take, 250 ms for each post it made, to
post the summary with every plan, and to leave alone an identity's
notification it had itself posted as the plan draws it. The third
relay case failed before that change and passed after it.

*What #840's reviews then changed, and what ran after them.* The
relay's skip went from its own record to what the system shows, and
the summary stopped cancelling on a tap, which by that commit's own
account had cancelled the identities' notifications under it
(d97158827); a notification the relay
cancelled is posted again, and a skip records what it skipped
(0954c249d). `post()`'s doc on `main` states the rule as those left
it; the wait is unchanged. The opening case gained a check that,
once the window has focus again after the tap on the collapsed group,
the other identity's notification, still counting one, and the summary
are posted and the front identity's is gone. An assertion on what is
posted between the tap and that read was added (d97158827) and then
removed (8c25c63ac), so no case tells a tap that cancels the front
identity's notification from the read that withdraws it. The two
alert cases gained another way of counting an alert from the log, and
a tenth case was written,
`a_dismissed_childs_identity_stays_dismissed_until_its_own_news`.
`post()`'s doc names those four as "Run on the A40 (2026-12-05)", and
neither the tree nor #840's record says which commit that run
installed. No record has the other six of the nine (Remove, Make
default, the two of acceptance 16 and 17 as posted records, the
dismissed last one, the shed case) run against the relay as `main`
holds it.

*How an arrival is made on a phone:* the phones' profiles trust no
peer, so the cases count an arrival through a debug-only hook that
runs the hub's own rule and stores no row
(`the_arrival_hook_counts_as_a_received_update_counts`,
`crates/human/android-platform/src/hub.rs`); the release APK has no
such hook. A network arrival reaching the hub on a phone is therefore
not what these cases show.

*Not run, carried by name to this stage's close.*

- The Pixel 9a (API 37): none of the cases. The phone answered "No
  route to host" from the build host through 2026-12-05. The cases
  count an alert by a log line One UI writes, so what the Pixel gives
  in its place is unknown until it runs.
- The lock screen's draw, and the two lock-screen settings variants
  (sensitive content shown or hidden, notifications on or off): the
  cases read posted records under the phone's values as they stood.
  Changing those settings on a test phone is the owner's word, not
  given as this note is written. With the draw go the clauses of
  acceptance 16 and 17 that are only a lock screen's: the same entry
  with news in one identity of two (the cases read then that the
  summary is still posted, by its tag, and not its visibility, its
  title or its sub-text),
  "the lock screen then shows no entry" after a switch and after the
  dismissal, and acceptance 17's entry side by side with the one for
  two identities.
- Seven clauses of acceptance 16 that no case asserts, read on `main`.
  Each notification naming its identity in its header: the cases read
  that a sub-text is there, and the plan's host tests alone that it is
  the name (above). That the transition names the identity before any
  of its content: the opening case reads which identity is in front and that the
  transition holds focus, and its own doc says it shows no order. The
  lock screen's entry opened and then unlocked: the same doc. News to
  the identity in front of a focused window raising no notification:
  every arrival a case makes is made with the shade holding focus, or
  for an identity not in front. News to the other identity raising
  its notification with the first in front of a focused window again:
  the one such arrival is made with the shade holding focus (above).
  A Remove clearing its identity's
  shown notification and the summary: the three relay cases Remove
  an identity whose notification, by the relay's code, the system
  still shows, and no case reads the notifications after a Remove.
  And the dismissed last one with the app in the background: the case
  runs with the app in front under the shade, as the file's own doc
  says every notice case does.
- Two smaller reads. "In one group" (acceptance 16) is read from the
  shade drawing one collapsed group, no case reading a record's group.
  And acceptance 17's "as on `main`": the one-identity case reads the
  records it posts and compares them with no earlier form.
- Make default's snackbar Undo by keys (acceptance 14a's second
  half): a key sent over adb took about 2.2 s on the A40 against the
  snackbar's 6 s. On the host the view's test shows the Undo's intent
  (`make_default_done_shows_its_undo_and_moves_focus_to_the_title`,
  `crates/human/ui-slint/tests/identities.rs`) and the model's shows
  focus on the overflow button after it
  (`focus_goes_to_the_pages_title_when_the_overflow_is_left_empty`,
  `crates/human/ui-model/src/identity_default.rs`); no phone shows
  either.
- The Keystore alias's failed retirement (acceptance 13's
  Android-only run at the alias):
  no seam fails it.
- TalkBack (acceptance 23): waits on the accessibility tree (§21).
- All ten cases against the relay as `main` holds it, at a named
  commit: four are read here as run once on the A40 at a commit not
  recorded and six as not run against it (the paragraph above). The
  re-run goes with the Pixel's.
- Seen once on the A40 and not reproduced: after a service stop and
  start, Your identities opened with focus on the app bar's card
  control and not on the page's title.

*The relay's standing risks, from #840's four blind reviews, none
settled by a test.* `post()`'s doc cites that review for the first
two; this note is the record it may name in its place.

- A notification this process cancelled is posted again even when the
  system still lists it, and a skip records what it skipped, so that a
  dead process's leftover the person dismisses stays dismissed. No
  case reaches either on purpose: the first is a window of
  milliseconds in the system's own queue, the second needs an arrival
  between a new process's start and the relay's first post. The
  re-creation case may cross the first by chance, which only a run
  that logs the branch would show.
- A tap on an identity's notification, which the system then cancels,
  is read as shown until the cancel lands and so as dismissed after
  it. That is the person's own act and agrees with the design's §9; no
  case checks it.
- A first post the system sheds without showing is not told apart from
  one the person dismissed, and comes back with that identity's next
  change alone. The platform's rate sheds updates of a notification
  already posted, as the review read it; One UI is not checked.
- After Clear all, a change that is not news posts the summary with no
  identity's notification under it. How API 30 draws that is not
  checked.
- The wait is after a take, and one take posts every identity's
  notification and the summary together. The one measurement that
  this stays under the system's rate is three identities on the A40;
  the case at the bound of identities is not written.
- The cases' own reads: the shade is cut from InterWeave's header to
  the next header, so an item below it that has none would be read as
  InterWeave's; the log is read from a buffer that can rotate in a
  long case; a filtered notification dump may still print other apps'
  group and record keys in some sections; and a Make default case that
  fails midway leaves the default on the identity it created.

*Still owed for step 3 on Android before this stage closes:* the items
above; Turn off, Turn on and a start with the first identity off
(rust-ui-dev-01's j359, the note of 2026-12-04; overtaken on one phone
by #849, the note of 2026-12-06 (ii) below); and the replacement
(the note of 2026-12-05; overtaken on one phone by #851, the note of
2026-12-06 (iii) below). Until the Pixel runs, every device clause
that ran here ran on one phone and one API level, and six of the nine
cases against a relay the reviews then changed.

**2026-12-06, the join of a channel per identity is built on the
desktop and the command line.** The fourth of the items the owner's
word of 2026-12-03 ordered built. #841 (rust-ui-dev-02's j219, on
`main` at 70e15d6ce) holds the store's table at schema v18, the
session's join facade (p2p-network-dev-02's supply, folded there) and
the model; #844 (on `main` at 62b658961) carries Join and Leave out in
the engine, draws them on the desktop, and gives the command line
`channels`, `channels join` and `channels leave`. Read by this note's
writer on `main` at 62b658961, each case found by its name; nothing
was run for it. By their author's record (INFO 01a249ec-0269) the
desktop end-to-end suite passed against the shipped daemon on #844's
head, ffc702fd0, 151 cases.

*What `human-client-ui.md` §13's two channel bullets rest on, end to
end against the shipped daemon* (`tests/desktop-e2e/tests/human_app/channels.rs`
unless another file is named):

- Two identities that each joined one channel:
  `a_post_is_committed_once_under_each_joined_identity_and_read_and_kept_apart`.
- A Join under B held by B's session and by no other, and joined again
  by B's session alone after a restart:
  `a_join_under_b_is_bs_alone_and_b_joins_it_again_after_a_restart`.
- A Join the session refuses:
  `a_join_the_session_refuses_stores_nothing_and_is_not_tried_again`
  (the profile's `max_subscriptions` at 1; "not tried again" is read
  as no post reaching B for 60 s after the refusal, once there is
  room).
- Leave: `leave_under_b_keeps_its_posts_cancels_the_waiting_one_and_takes_no_later_post`,
  which also reads the left channel as not joined after a restart.
- The configuration's channel:
  `the_configurations_channel_is_the_first_identitys_with_no_leave`.
- Remove: `remove_of_b_leaves_no_row_of_its_joins`.
- Of no §13 clause, and of STATE.md's sentence that a row whose join
  is refused when its session opens stays a row: the same file's
  `a_stored_join_refused_at_the_open_leaves_the_session_open`.
- The command line:
  `the_command_lines_join_and_leave_as_b_are_what_the_desktop_shows_next`,
  and in `tests/desktop-e2e/tests/human_cli.rs`
  `the_channel_verbs_name_their_identity_and_join_list_and_leave_as_it`
  and `the_configurations_channel_is_the_first_identitys_on_the_command_line`.

*Clauses of those bullets that no end-to-end case reaches,* each
named in #844's own account as not verified end to end, with the layer
of the case each rests on. "Over the fake" is a crate's own test of
its public surface with a scripted session or device in the daemon's
place, the store a real one on disk in app-core's; "headless" is the
desktop program's engine, model and view, the view built with no
window of the operating system, and no daemon; "unit" is a test beside
the source.

- A Join whose answer is lost: over the fake,
  `a_join_whose_answer_is_lost_writes_no_row_is_left_and_what_it_took_stays_unread`
  (`crates/human/app-core/tests/channels.rs`), and the session's side
  in `crates/human/transport-client/tests/joins.rs`, with
  `a_post_of_a_join_unanswered_at_the_close_is_dropped`.
- The 65th: over the fake,
  `the_65th_join_is_refused_before_the_session_is_asked`
  (`crates/human/app-core/tests/channels.rs`); on the command line a
  unit case over the fake network,
  `the_65th_join_from_the_command_line_is_refused_by_name`
  (`apps/human-cli/src/channels_tests.rs`), and as a process with no
  daemon `a_held_channel_and_the_65th_are_answered_with_no_daemon`
  (`apps/human-cli/tests/process.rs`).
- A Leave on a graphical client whose count cannot be read or whose
  recount is higher, in either of the two counts the dialog told, the
  posts waiting and those of them that may have reached the channel:
  over the fake, `counts_that_cannot_be_read_refuse_the_leave`; for
  the total, `a_leave_with_more_pending_than_told_deletes_nothing` and
  `a_post_raced_after_the_count_refuses_the_leave_it_was_not_told_of`;
  for the posts that hold an attempt, the total no higher,
  `a_leave_after_an_attempt_gained_since_the_count_deletes_nothing`
  and
  `an_attempt_raced_after_the_count_refuses_the_leave_it_was_not_told_of`
  (`crates/human/app-core/tests/channels.rs`). The Leave act carries
  both counts from the dialog, a unit case of the model,
  `the_leave_carries_the_two_counts_the_dialog_tells`
  (`crates/human/ui-model/src/model/channel_acts.rs`), and the store
  compares both inside the Leave's transaction, in
  `crates/human/store/tests/channel_joins.rs`:
  `leave_with_more_pending_than_told_deletes_nothing_and_says_how_many`,
  `a_leave_refused_for_an_attempt_gained_since_the_count_deletes_nothing`
  and `a_higher_total_refuses_whatever_the_told_attempted_count`
  refuse, and `fewer_attempted_than_told_with_more_unattempted_leaves`
  and `fewer_in_both_counts_leaves` leave. The command line's
  refusal of a confirmed leave with more pending is reached end to
  end, in `the_channel_verbs_name_their_identity_and_join_list_and_leave_as_it`
  above, which also runs a verb that names no identity with two held;
  each has a second case below it, the unit
  `a_leave_whose_recount_is_higher_than_confirmed_is_refused_and_changes_nothing`
  (`apps/human-cli/src/channels_tests.rs`) and the process with no
  daemon `a_channel_verb_naming_no_identity_with_two_held_is_refused`
  (`apps/human-cli/tests/process.rs`). The command line's second
  count, `--may-have-reached`, is reached by no end-to-end case: unit
  cases over the fake network,
  `a_leave_whose_recount_is_higher_only_in_may_have_reached_is_refused`
  and `leave_confirming_both_counts_cancels_the_attempted_post_too`
  (`apps/human-cli/src/channels_tests.rs`), and of the arguments
  `may_have_reached_goes_with_confirm_leave_alone_and_is_never_echoed`
  (`apps/human-cli/src/cli.rs`).
- A waiting post whose attempt may have reached the channel, said by
  nothing to be unsent: the Leave dialog's line for one is read by a
  unit case of the model, `each_count_line_shows_only_when_not_zero`
  (`crates/human/ui-model/src/model/channel_acts.rs`), and the count
  is the facade side's `leave_counts`, which counts a waiting row
  where the store holds an attempt of it or it is in flight, and does
  not read what its last attempt reported, so that the dialog tells
  what the store's recount will compare: over the fake,
  `leave_cancels_the_pending_posts_in_the_facade_too` for a post
  attempted before this process, and
  `a_channel_whose_post_never_left_is_left_its_post_told_as_may_have_reached`
  for a post whose one attempt was refused as never having left
  (`crates/human/app-core/tests/channels.rs`). No case was found that
  counts a row in flight with no attempt stored, and no case was
  found that reads the dialog's or the snackbar's words for one
  against a session.
- A Leave held past its bound: over the fake,
  `a_leave_taken_up_past_its_bound_deletes_nothing_and_ends_failed`
  (`crates/human/app-core/tests/channels.rs`), and headless, on the
  desktop's queue,
  `a_leave_held_on_the_queue_past_five_seconds_ends_failed_and_changed_nothing`
  (`apps/human-desktop/tests/channels.rs`).

*The replacement's stored-joins clause reaches a person on the
desktop.* The roster reads whether the old identity holds a join and
the root passes the answer to the model
(over the fake, `the_replace_count_says_whether_the_old_identity_holds_a_join`,
`a_join_table_that_cannot_be_read_says_nothing_and_refuses_no_replacement`,
`a_replacement_identity_holds_no_join_row_and_joins_nothing_of_the_configuration`,
`crates/human/app-core/tests/replacing.rs`; the view drawn from a
model with no engine behind it,
`the_replace_dialog_says_the_new_identity_joins_none_of_the_old_ones_channels`,
`crates/human/ui-slint/tests/replacing.rs`). No end-to-end case of a
replacement holds a join, and the doc of
`tests/desktop-e2e/tests/human_app/replacing_first.rs` still lists
`KeyReplaceChannels` as not built. A first identity turned on again
joins its rows and the configuration's (over the fake,
`an_identity_turned_on_again_joins_its_rows_and_the_configurations`,
`crates/human/app-core/tests/turn_off.rs`).

*A defect the end-to-end cases found, fixed in #844.* The desktop's
pump took the identity change acts before the model's turn alone, and
a Leave's two acts are made in that turn, so on a quiet window Leave
channel opened no dialog and a confirmed Leave stayed at Leaving
(cc1a2ad48; `a_leave_pressed_reaches_the_facade_in_the_same_pump`
timed out on the old pump).

*Not proved by these,* by #844's account and found in no test here:
anything on Android; a screen reader's speech, the end-to-end cases
reading the accessibility tree's names and no reader; right-to-left
layout and text at 200 %. *Not built:* the line of the command line's
`identities remove` listing that names the channels joined (the design
has no key or text for it), and a `channel` field in `conversations
--json`. Every text of the Join page, the Leave dialog and the three
verbs is a placeholder, ux-designer's to place and language-culture's
to read. The command line's other acting verbs still run as the first
identity where none is named (the census's bullet, rust-ui-dev-02's
j198 item 6). #844's description names six choices no ruling covers,
among them a Leave whose row is already gone counting as done and the
shape `--pending <n>`; they stand as the build's and are ruled by
nothing here.

*For the pre-cut record of 2026-12-03 (iv):* `conversations --json`
lists a joined channel before any post, its `last_id` null, which a
reader of that output written against `v0.4.0` has not met; and the
command line gains the three verbs.

*Android: a Join and a Leave reach a person there, and neither is
tested there.* #844 says no Join or Leave is drawn on Android. Read on
`main` at 62b658961 by this note's writer and by rust-ui-dev-01 (REPLY
01a249f3-cf55), run by neither and on no phone: the Chats menu's first
item, Join a channel, stands in the view both programs draw under no
condition (`crates/human/ui-slint/ui/app.slint`), Android makes that
view (`apps/human-android/src/activity.rs`), its inputs are wired where
every screen's are (`wire_screens`, `crates/human/ui-slint/src/lib.rs`),
the model side both programs share turns them into the Join's command
and the Leave's acts, the engine both share carries them out, and the
start's stored joins come from that engine, which Android's roster
runs. So a Join reaches a person on Android as an added identity's
Replace did (the note of 2026-12-05), by inheritance and with no test
there. A Leave's acts are made in the model's turn and Android's loop
took the change acts before the turn alone, so a Leave pressed on a
quiet window there waits as the desktop's did before cc1a2ad48.
rust-ui-dev-01 keeps the item and brings the drain forward on their
j359 branch, with a host test of a Leave reaching the hub in the same
pass; not on `main` as this note is written. Not traced by either
reader: how the Join page is drawn at a phone's width with the
keyboard up, and what the service's stop leaves of a Join in flight.
The replacement's stored-joins line is on the same shared path, the
roster reading the joins for any root, so it is read here as built on
Android for an added identity by inheritance, its draw there not
traced.
*Still owed on Android before this stage closes:* that drain; Join and
Leave run on a phone, and their placement by ux-designer (j359, item
5). Until then both §13 channel bullets are met on the desktop and the
command line alone, and a release cut before item 5 lands ships a Join
and a Leave on Android that no device has run.
(Overtaken for the drain and for Join and Leave on one phone by #849;
the note of 2026-12-06 (ii) below.)

**2026-12-06 (ii), Turn off, the Leave drain and a Join and a Leave
are run on Android, on one phone.** #849 (rust-ui-dev-01's j359 and
j365, on `main` at c7ac04022) overtakes three "owed on Android" lines
above: the note of 2026-12-04's on Turn off, the note of 2026-12-06's
on the drain and on Join and Leave run on a phone, and for those items
the "Still owed for step 3 on Android" line. Read by this note's
writer on `main` at c7ac04022, each case found by its name; nothing
was run for it, and every device result below is their author's record
(#849's description): a Samsung A40, API 30, 2026-12-06.

- Turn off and Turn on crossing the hub to the roster, over the real
  embedded host:
  `the_first_turned_off_is_listed_off_and_a_start_with_no_front_recorded_puts_the_default_in_front`
  (`crates/human/android-platform/tests/changing.rs`), which also holds
  an added identity's Turn off refused. On the phone:
  `turn_off_on_the_phone_writes_enabled_and_the_first_stays_in_front_across_a_start`
  (`tests/android-e2e/tests/identity_change.rs`), passed there, as did
  the Make default case beside it.
- The drain: `a_leave_pressed_reaches_the_hub_in_the_same_turn`, a
  unit case in `crates/human/android-platform/src/start_rules.rs`
  (49de65107). The device's Leave cases pass with it, and nothing in
  them shows the window was quiet when Leave was pressed, so on a
  device the fix is unproved by itself.
- Join and Leave on the phone, by keys and with no peer, five cases in
  `tests/android-e2e/tests/channel_join.rs`, each passed there:
  `chats_menu_opens_on_join_a_channel_with_one_identity_and_with_two`,
  `a_join_under_the_second_identity_is_its_row_and_its_alone_across_a_restart`,
  `each_grammar_refusal_leaves_the_page_and_the_chats_rows_as_they_were`,
  `leave_under_the_second_identity_takes_the_empty_channels_row_away`
  and `removing_the_identity_that_joined_a_channel_leaves_the_phone_as_found`.
  So the Join page is drawn on Android, reached from the Chats menu's
  first item, which the note above left untraced.
- The Android crates' comments on the identity acts name the act by
  its type (3f859c845); the eight the note of 2026-12-04 counted were
  not each read for this mark.

*What those device cases read, and what they do not.* A case reads the
debug build's trace of the page and the focus key, and files of the
app's own directory; it reads no text, Slint's Android backend having
no accessibility tree. Not proved by them, by the files' own accounts:
any label, snackbar, refusal reason or count a person sees; the stored
join itself, the store being encrypted, the Chats row after a restart
standing for it; that a refused Join sends nothing; an id typed with
`#` or a capital, and the refusal of 65 "é" for its character, none
of which `adb` can type; a Leave of a channel that holds a post; a post arriving or
sent, the session's refusal and everything else that needs a peer;
that the runtime stops serving an identity turned off.

*A defect of `main` between #844 and #849, for the pre-cut record of
2026-12-03 (iv).* From 62b658961 the Chats menu opens on Join a
channel, and the device driver's step into that menu waited for its
former first item, so every android-e2e case that goes through the
menu (Peers, Trust, Your identities) failed on `main` until adc11232c.
A device run for the release is taken at c7ac04022 or later.

*Still owed on Android before this stage closes* (rust-ui-dev-01's
j359, by #849's own list): the Pixel's run of these cases, no address
of it having answered on 2026-12-06, so every clause above ran on one
phone and one API level; rename; Move with the route-delete control,
whose shared half is not on `main`. And from the notes above, in no
list of #849's: the placement of the Join page and the Leave dialog by
ux-designer, and the first identity's replacement there (the note of
2026-12-05), whose two waits, Turn off and a start with the first
identity off, are on `main` with this.
Until the Pixel runs, one phone shows this much and no more: Turn off
written to the overlay and the first identity kept in front across a
start, gate (b)'s "listed as off" resting on Android on the host case
and on no phone; of the first §13 channel bullet, that an identity
that never joined a channel shows no row of it, every clause of a
post unrun on Android; of the second, a Join, a Leave and a Remove by
the focus trace. On the desktop and the command line both bullets
stand as the notes above say.
(Overtaken for the first identity's replacement on one phone, and for
rename on the host, by #851; the note of 2026-12-06 (iii) below.)

**2026-12-06 (iii), the replacement is run on Android, for an added
identity and for the first, on one phone.** #851 (rust-ui-dev-01's
j364, on `main` at ea0d61dbc) overtakes the note of 2026-12-05's
"Still owed before this stage closes: the replacement on Android", its
bullet "A root says whether it replaces the first identity, and only
the desktop does", and for the replacement the owed lines of the notes
of 2026-12-05 (ii) and 2026-12-06 (ii). Read by this note's writer on
`main` at ea0d61dbc, each case found by its name and the switch by its
call; nothing was run for it, and every device result and every
mutation below is their author's record (#851's description): a
Samsung A40, API 30, 2026-12-06.

- **An added identity.** No change of the program was needed: the act
  ran as `main` already offered it, so what the note of 2026-12-05
  read as built by inheritance is now driven there. Over the real
  embedded host, store, roster and facade thread
  (`crates/human/android-platform/tests/replacing.rs`):
  `an_added_identitys_replace_crosses_the_hub_and_the_new_identity_is_held_in_front`.
  On the phone, passed:
  `replace_on_the_phone_makes_one_new_identity_and_takes_the_old_ones_key_and_entry`
  (`tests/android-e2e/tests/identity_change.rs`), the old identity's
  key file, overlay entry and Keystore alias gone after it.
- **A replacement stopped by the service's end,** which that note left
  untraced:
  `a_replace_stopped_by_the_services_end_is_told_at_the_next_start_and_finished_there`
  (the same host file). The stop it holds is one point, after the new
  key is sealed, which the case asserts, and before its add is sent,
  which its doc gives as read from the code and the case does not
  assert; the next start tells the
  replacement as not finished with the new identity held beside the
  old, and Finish replacing makes no second key. On no phone.
- **The first identity.** Android's root now asks for the first
  identity's replacement as the desktop's does: both of the service's
  rosters, with the network and offline, are built with
  `Roster::replacing_first()` (`crates/human/android-platform/src/service.rs`),
  and `ViewSide::replacing_first()` tells every model it makes
  (`crates/human/android-platform/src/view_side.rs`, called from
  `apps/human-android/src/activity.rs`;
  `every_model_made_offers_the_first_replace_once_the_root_says_it_replaces_it`).
  Host:
  `the_first_identitys_replace_turns_it_off_marks_it_and_a_start_tells_it_replaced_by`,
  which also holds a second Replace and a Finish replacing refused.
  On the phone, passed twice:
  `replace_of_the_first_on_the_phone_turns_it_off_and_makes_the_new_one_the_default`.
  So neither program that draws the page refuses the first identity's
  replacement any more, the roster's switch standing with both setting
  it.
- **Rename,** of the note of 2026-12-06 (ii)'s owed list: a host case,
  `a_card_saved_after_the_switch_renames_the_identity_in_front_and_no_other`
  (`crates/human/android-platform/tests/changing.rs`). On no phone.
  (Overtaken by #869: a device case passed on both phones; the note
  of 2026-12-10 (ii) below.)

*Found by the phone's run: a first identity made at Android's
onboarding has no card, and is offered no Replace until a name is
saved on its page.* The model offers Replace only where the old card
has a name to make the new card from (`offers_replace`,
`crates/human/ui-model/src/identities.rs`), on any identity. The
design says so of an added identity alone
(`design/2026-10-24-identity-key.md` §5.1 and acceptance 21, whose
three ways to no card are all an added identity's) and names no first
identity without a card; Android's onboarding makes one. So a person
there who never opened Your card and whose key is lost reads
`KeyNoNewKey` with no action, as before #851, and nothing on that page
says that saving a name brings Replace. The build's rule is the
design's rule carried over, not a decision of this case. ux-designer's
to say: whether that page tells the person, or the replacement of a
first identity with no card takes a name another way. Both passing
runs of the first identity's case found the card already named, an
earlier failed run having saved it, so "after a Save of a name,
Replace shows" is passed by no run on the phone, for the first
identity or an added one. Whether a first identity on the desktop can
stand without a card was not read for this note.
(Overtaken for what the design says, and for both of the two
questions, by #835 and #853; for what that page says of a saved name,
by #857; the note of 2026-12-07 below and its mark.)

*Not proved by these,* by #851's own account: any text a person reads,
the dialog and the progress line being traced by focus key and not
inspected, their draw being the shared view's at 1000 px
(`crates/human/ui-slint/tests/replacing.rs`); TalkBack (identity-key
§8); a stop at any other point and a process death mid-replacement on
Android, the cuts at every point being app-core's over its scripted
device (`a_cut_after_each_point_leaves_what_the_next_start_reads`);
the carry of contacts, trusted peers and the share-again list, and the
confirmation's stored-joins line, no run having a peer or a join; the
Pixel.

*Left on the A40 by the runs:* the first identity's own card carries a
name it did not have, `first` and six digits. A device run that
expects a first identity with no card does not find one there.

*Still owed on Android before this stage closes,* of this note's
subject and the note of 2026-12-06 (ii)'s: the Pixel's run of these
cases and of #849's; rename on a phone; Move with the route-delete
control; the placement of the Join page and the Leave dialog by
ux-designer; the first identity with no card, above. The stopped
replacement ran on no phone, and no one is asked for that run as this
note is written. This list is not the whole of what Android owes, and
neither was the note of 2026-12-06 (ii)'s: the items the note of
2026-12-05 (ii) carries by name to this stage's close stand unmarked
(the Pixel's run of its cases, the lock screen's draw and its two
settings, the seven clauses of acceptance 16, the two smaller reads,
Make default's Undo, the Keystore alias's failed retirement, TalkBack,
the relay cases at a named commit, the focus seen once), and so does
the switch's device case, which the note of 2026-12-02 records as run
on neither phone
(`the_switch_to_the_added_identity_and_back_is_taken_on_every_acting_screen`).
The refused-replacement notice of the note of 2026-12-05 is owed on
every surface, built on none. (Overtaken by #850 and #872: built and
tested on the desktop and over Android's host, on no phone; the note
of 2026-12-10 (ii) below.) With
this note the §13 replacement bullet is met on Android on one phone
and one API level for what a focus trace and the app's files show,
and for the carry and for every text by the desktop's cases and the
shared code alone.

**2026-12-07, the design names the first identity with no card.** #835
(ux-designer-01's, on `main` at 7fb4413b3; its commit baadcbd23)
overtakes, in the note of 2026-12-06 (iii)'s paragraph "Found by the
phone's run", the sentence that the design said the rule of an added
identity alone and named no first identity without a card. That was
true of `main` at ea0d61dbc, where that note was read, and #835 landed
after it. #853 (ux-designer-01's, on `main` at 5f117edad; its commit
e26f3fc20 adds the line, 1413dd151 and 3dd70355a give §5.1 the text
read here) then answers the first of that paragraph's two questions.
Read by this note's writer on `main` at d425ca412; nothing was run for
it.

- **What the design now says.** `design/2026-10-24-identity-key.md`
  §5.1: the first identity is not offered Replace while it has no card
  to take a name from, its card never saved (rust-ui-dev-02's Q10,
  #835); its page shows the block with no Replace, Try again and no
  `KeyNoNewKey` for "temporarily unusable" and `KeyNoNewKey`
  otherwise, and once a name is saved there Replace is offered.
  Acceptance 21 carries the case beside the added identity's, as the
  next bullet gives it. So the
  build's rule (`offers_replace`,
  `crates/human/ui-model/src/identities.rs`) is the design's for the
  first identity too, a decision of this case and no longer a rule
  carried over.
- **Of the two questions left to ux-designer,** both are answered.
  The second, by #835: the replacement of a first identity with no
  card takes its name no other way than a Save on its page. The first,
  whether that page tells the person so, by #853: where the page
  allows Save, a line stands in Replace's place saying that a saved
  name brings Replace (`KeyReplaceNeedsName`, §5.1 and its row in the
  design's table of texts, a proposed text there), after `KeyNoNewKey`,
  or after Try again for "temporarily unusable"; it is text and not a
  stop of its own, and it shows where the card has no name and this
  client would offer Replace on this page if the card had one.
  Acceptance 21 carries it for the added identity and for the first:
  `KeyNoNewKey`, `KeyReplaceNeedsName` and no Replace, then Replace
  when the page is opened again after a Save of a name.
- **Not built.** No file under `apps/` or `crates/` names
  `KeyReplaceNeedsName` on `main` at d425ca412 (a search of the tree
  for the name), so on the desktop and on Android such a page shows
  its block (`KeyNoNewKey`, or Try again for "temporarily unusable")
  and nothing that says a saved name brings Replace. The
  build is asked of rust-ui-dev by REQUEST as this note is written.
  (Overtaken by #857, rust-ui-dev-02's j232, on `main` at 95e5961d9.
  The model carries the line where Replace would be offered and the
  card has no name (d8a52658c,
  `crates/human/ui-model/src/identity_replace.rs`); the view the
  desktop and the APK share draws it as text and no Tab stop
  (51c6a5000, `a_nameless_card_reads_that_a_saved_name_brings_replace`);
  the desktop reads it through the window and reads Replace after a
  Save of a name, for an added identity and for the first (dd23aafd0,
  `apps/human-desktop/tests/replacing.rs`); on Android's root, which
  #851 made say that it replaces the first identity, a host case
  holds that every model made carries the line (8b2511eb3, a test and
  no other change,
  `every_model_made_says_a_saved_name_brings_replace_on_a_nameless_card`).
  On Android that is the host case and the shared view's draw, and no
  phone's run. The text is still the design's proposed one. Read by
  this mark's writer on `main` at 95e5961d9; nothing was run for it.)

*Still owed, of that paragraph:* the build of `KeyReplaceNeedsName` on
the desktop and on Android; a run of "after a Save of a name, Replace
shows" on a phone, for the first identity or an added one, which
neither pull request changes; whether a first identity on the desktop
can stand without a card, still unread. In the note of 2026-12-06
(iii)'s owed list, "the first identity with no card" now reads as
these three.
(Overtaken for the first of the three by #857, as the mark above
says. The other two stand: no phone has run "after a Save of a name,
Replace shows", and the desktop's case of the first identity sets its
state up over a scripted device, which does not say whether a start
of the desktop app can leave a first identity without a card.)

**2026-12-08, Remove from this contact is built in the desktop's
window, and Move below the window.** #867 (rust-ui-dev-02's j225, read
at its head fd3ff7252, which carries this note) overtakes in part the
"Move of a route between two contacts" line of the census's "Not
built" list (the note of 2026-12-02) and builds part of what the
owner's "Build" of 2026-12-03 asks of Move. It rests on the texts #865
put on `main` (at 605e17041): `human-client-ui.md` §13's bullet on a
contact that holds two or more routes, STATE.md's sentence that a Move
changes the route row's contact and nothing else, and the design's
(`design/2026-10-21-contact-cards.md` 6.1 and 6.3,
`design/2026-11-04-identities.md` §10). Read by this note's writer in
the tree at that head; nothing was run for it. The pull request's
description gives its unit counts and says each check was mutated; it
names a comment for the runs of its two desktop-e2e cases, and the
pull request held no comment when this note was read.

- **The store.** A Remove holds the route row it deleted, and its Undo
  writes the row back whole, its key with it (`delete_route_for_undo`,
  `restore_route`, `crates/human/store/src/store/contacts.rs`;
  `a_removed_route_is_written_back_with_its_key_and_every_column`,
  and three cases of an Undo refused once the route is under another
  contact, its contact is deleted, or its contact holds a route of
  that PeerId). A Move changes `contact_routes.contact_id` and no
  other column, so the schema stays at version 18
  (`a_moved_route_keeps_every_column_but_its_contact`). Where the
  route was the source contact's last, the same transaction deletes
  that contact, and the Move's Undo writes it back first, with its
  values and their sources
  (`moving_a_contacts_last_route_deletes_the_contact_and_the_undo_writes_it_back_with_its_values_and_sources`).
  A refusal is typed and writes nothing (`a_move_is_refused_and_writes_nothing`,
  `a_moves_undo_is_refused_once_what_it_needs_has_changed`; all in
  `crates/human/store/tests/contacts.rs`).
- **An Accept's Undo** answers `Undone`, `Gone` or `Withheld`
  (`undo_accept_outcome`). `Withheld` is the two cases Move makes
  possible, and in both the store writes nothing and the caller
  answers the Undo as withdrawn. In the first, the contact the Accept
  created holds a route the Accept did not write, so nothing is
  deleted (`an_accepts_undo_never_deletes_a_route_the_accept_did_not_write`
  at the store, the layer that deletes;
  `an_accepts_undo_on_a_contact_that_gained_a_route_is_answered_as_withdrawn`,
  `crates/human/app-core/tests/cards.rs`). In the second, the Accept
  updated a contact and recorded its route's first key, and a Move
  then took that route to another contact, where the Undo cannot take
  the key back
  (`an_accepts_undo_is_withheld_once_a_move_took_its_route_to_another_contact`).
  An Accept that found the key already recorded wrote nothing to the
  route, so its Undo is still `Undone` after such a Move
  (`an_accepts_undo_of_a_recorded_key_commits_once_a_move_took_its_route`;
  both in `crates/human/store/tests/contacts.rs`).
- **The model and the facade.** A contact page's route row says its
  PeerId's trust, and only from a trust list the daemon gave; while
  that list is unread one line above the rows says so
  (`ContactTrustUnread` and its forms;
  `a_route_rows_trust_is_said_only_from_a_list_the_daemon_gave`,
  `a_contact_pages_trust_line_stands_only_once_the_set_is_unread`,
  `crates/human/ui-model/src/model/cards.rs`). The row carries Open
  conversation and a route menu, and the menu holds Remove from this
  contact while the contact holds that route and another, and nothing
  on a contact's only route
  (`the_route_menu_holds_remove_only_while_the_contact_holds_two_routes`).
  Remove and Move each show a snackbar with an Undo, and each hold is
  withdrawn on its events
  (`a_removed_routes_undo_is_withdrawn_on_each_of_its_three_events`,
  `a_moves_undo_is_withdrawn_once_a_card_on_the_moved_route_is_accepted`,
  `crates/human/app-core/tests/cards.rs`). A Move whose confirmation
  no longer holds writes nothing and is answered as not moved
  (`a_move_whose_confirmation_no_longer_holds_writes_nothing_and_says_not_moved`).
  Focus after each act and each refusal goes where the identities
  design's F14, F15, F16, F20 and F33 put it.
- **The title of a two-route contact.** Each conversation of a contact
  that holds two or more routes is titled by the name and the short
  PeerId, once where another contact's name is the same too
  (`a_two_route_contact_whose_name_is_shared_carries_its_peer_id_once`),
  and by the name alone again when the contact is back to one route.
  Where the identity in front has another conversation with that
  route's PeerId, the title adds the route's label after the PeerId
  (`ContactTitleTwinBoth`, contact-cards design 6.1;
  `a_two_route_contacts_title_adds_its_route_beside_any_other_conversation_with_its_peer_id`,
  `crates/human/ui-model/src/model.rs` and its cases in
  `model/cards.rs`). That is §13's two-route bullet for the
  conversation titles.
- **The view.** The view the desktop and the APK share draws the route
  rows with their trust, Open conversation and the menu
  (`crates/human/ui-slint/tests/cards.rs`, six cases, among them
  `a_route_rows_menu_holds_remove_only_with_two_routes_and_is_absent_when_empty`
  and `the_route_menu_closes_on_escape_with_focus_on_its_button`). The
  menu's Move is off on every row, and no button of the view sends the
  model's Move. (Overtaken: the menu's Move opens the picker; the note
  of 2026-12-09 below.)
- **The command line.** `contacts route move <contact>
  <peer>/<endpoint> <to> [--json]` moves at once, with no `--confirm`.
  It prints that the source contact was deleted when the route was its
  last, and `--json` carries `deleted_contact`, the source's id or
  null. A refusal exits 1 with nothing written
  (`a_route_is_moved_at_once_and_a_source_left_empty_is_said_deleted`,
  `a_move_is_refused_with_exit_1_and_nothing_written`,
  `apps/human-cli/src/cards_tests.rs`).
- **Through the programs.** `remove_from_this_contact_and_its_undo`
  (`tests/desktop-e2e/tests/human_app/moving.rs`) takes Remove and its
  Undo through the desktop's window over AT-SPI;
  `route_move_and_route_delete_run_as_the_binary`
  (`tests/desktop-e2e/tests/human_cli.rs`) runs both verbs as the
  built binary.

*Not built, and carried by name to this stage's close:*

- **Move in the window.** No picker and no confirmation, on the
  desktop or on Android, so a person moves a route from the command
  line alone. The design's test hook for a Move raced by another
  change (`INTERWEAVE_TEST_MOVE_RACE`, the identities design's acceptance
  list) is named by no file under `apps/`, `crates/` or `tests/`. Both are
  rust-ui-dev-02's next pull request (their j239 and j244).
  (Overtaken on the desktop: the picker, the confirmation and the hook
  were built after this note; on Android each stood as not built; the
  note of 2026-12-09 below.)
- **Copy PeerId in Move's confirmation.** The confirmation shows the
  full PeerId (contact-cards design 6.3) and comes with the window's
  Move. Its Copy PeerId is built there if the clipboard path serves
  it; otherwise it stands beside the route row's expansion with Copy
  PeerId, which this pull request does not build either. Whether
  either is carried past this stage's close is the owner's to say.
  (The window's Move came without it: the confirmation shows the full
  PeerId and holds no Copy PeerId; the note of 2026-12-09 below.)
- **The same-name mark on the Contacts row and the contact page's
  title.** §13 keeps its same-name bullet in force for both, and the
  design gives the page title the mark its row has (ux-designer's
  d80829a09, in this pull request). Not built here; rust-ui-dev-02's
  j253.
- **The route mark between two one-route contacts on one PeerId.** A
  contact with one route, beside another conversation with the same
  PeerId, is titled as before. The gap is older than Move: two
  contacts of one name on one PeerId need no Move to exist. Ruled on
  2026-12-08 as not owed with Move, and asked of no one as this note
  is written.
- **Delete contact as rust-ui-dev-02's j249 names it** ("Delete
  contact inline", their list's words). Not read by this note's
  writer.
- **Android.** No file under `apps/human-android` changes, no host
  case of the Android root draws a route row, and no phone ran any of
  this. The pull request's description says Android shows no route
  rows yet; this note's writer did not verify what the APK draws. The
  note of 2026-12-06 (iii)'s owed line, "Move with the route-delete
  control", stands whole for Android. (Overtaken by #874 for Remove
  from this contact, Move and their Undo, run on both phones; the
  note of 2026-12-10 (ii) below.)

*Added beyond the design:* `MoveUndone::TargetLeftEmpty`, the store's
refusal of a Move's Undo that would leave the target contact with no
route. The store's case holds it
(`a_moves_undo_is_refused_once_what_it_needs_has_changed`). By the
pull request's description no caller of the facade reaches it, because
a later Move or Remove replaces the hold first; no test was found that
holds that sentence.

With this note, of "Move of a route between two contacts with the
route-delete control in the view" the route-delete control is built on
the desktop and Move is built for the command line; exit gate (a)
still waits on the window's Move and on Android for both.
(Overtaken for the window's Move on the desktop; the gate waited on
Android for both still; the note of 2026-12-09 below.)

**2026-12-09, Move is built in the desktop's window.** rust-ui-dev-02's
j225 branch (`develop-qzapp/rust-ui-dev-02/feat/j225-window-move`, read
at f8794cb1c, which folds `main` at 940f31869; no pull request as this
note was written) overtakes the note of 2026-12-08's "Move in the
window" line for the desktop, and with it the desktop's part of the
census's "Move of a route between two contacts" line (the note of
2026-12-02). Read by this note's writer in the tree at that head;
nothing was run for it, and no review of the head had been posted.

- **The model.** The route menu's Move is offered while another
  contact of the identity in front holds no route of the row's PeerId
  (`move_is_offered_only_while_another_contact_holds_no_route_of_the_peer`).
  It opens a picker that lists those contacts in the list's order
  (`the_picker_lists_the_contacts_holding_no_route_of_that_peer_in_the_lists_order`),
  and a chosen row opens the confirmation, which shows the PeerId in
  full and says where the route is the contact's last
  (`the_last_route_is_told_and_its_move_says_so`). Both keep what they
  showed while the contacts change under them
  (`the_picker_and_confirmation_keep_what_they_showed_when_contacts_change`),
  so the press of Move is what finds a change, and is then answered as
  not moved. The window's Move is issued while the confirmation that
  says it shows: `offers` holds a window's `MoveRoute` to that, where
  #867 left it ungated. Cancel sends focus as the identities design's
  F33 puts it (`cancel_sends_focus_as_f33_on_the_contacts_as_they_are_then`;
  all in `crates/human/ui-model/src/model/route_move.rs`).
- **The view.** The picker opens with focus on its first row; a row is
  chosen by a click, Enter or Space; Cancel and Escape end the Move
  with focus on the menu's button; a Move done opens the target
  contact's page; a Move not moved closes the dialog and shows a
  snackbar with no Undo
  (`the_picker_opens_with_focus_on_its_first_row_and_its_note_above_the_rows`,
  `a_row_is_chosen_by_click_enter_and_space_and_nothing_is_asked`,
  `cancel_and_escape_end_the_move_with_focus_on_the_menu_button`,
  `move_done_opens_the_target_page_with_focus_on_its_title_and_back_to_the_list`,
  `not_moved_closes_the_dialog_and_shows_its_snackbar_with_no_undo`,
  `crates/human/ui-slint/tests/cards.rs`).
- **The hook.** `INTERWEAVE_TEST_MOVE_RACE` is read once, in a build
  with `test-hooks` on, and takes six values: `delete-only-target`,
  `route-to-listed`, `delete-chosen`, `remove-route`,
  `remove-other-route` and `move-other-route-in`
  (`a_move_race_is_read_from_its_six_values_alone`,
  `crates/human/app-core/src/test_hooks.rs`;
  `the_move_race_is_read_from_the_environment_once`,
  `crates/human/app-core/tests/move_race_env.rs`). Each makes its
  change through the store
  (`each_move_race_makes_its_change_through_the_store`,
  `crates/human/app-core/tests/cards.rs`); the desktop's side of it is
  `apps/human-desktop/src/move_race.rs`.
- **Through the programs.**
  `moves_picker_lists_and_choosing_or_cancelling_changes_nothing` and
  `a_move_lands_on_the_target_page_and_its_undo_restores_the_source`
  (`tests/desktop-e2e/tests/human_app/moving.rs`) take the picker, a
  Move and its Undo through the shipped client's window. Six cases in
  `moving_races.rs` beside it take five of the hook's values through a
  hooked client's window; each is `#[ignore]` and runs where
  `INTERWEAVE_HOOKED_DESKTOP` names that client, so the suite as CI
  runs it runs none of them.

*Not built, and carried by name to this stage's close:*

- **Android.** No file under `apps/human-android` or
  `crates/human/android-platform` changes on the branch: no picker, no
  confirmation and no form of the hook there. The identities design
  keeps its Move race runs on the Pixel blocked, not failed, until an
  Android form of the hook exists. The note of 2026-12-06 (iii)'s owed
  line, "Move with the route-delete control", stands whole for
  Android. (Overtaken by #874 for the two acts and their Undo; the
  hook's Android form stands as not built; the note of 2026-12-10
  (ii) below.)
- **The picker's rows.** A row is titled by the contact's name, and by
  the name with the short PeerId of its first route where another
  contact has the same name. The route mark between two contacts on
  one PeerId is not built for the rows, as for the titles (the note of
  2026-12-08, ruled that day).
- **Copy PeerId in Move's confirmation.** Not built; the route row's
  expansion with Copy PeerId is not built either. Whether either is
  carried past this stage's close is the owner's to say, as before.
- **Two runs through the window.** No hooked case takes
  `route-to-listed` through the window; the app-core case above is
  what makes that change. No case in the window takes an Undo of a
  Move or a Remove that the store refuses under `SIGUSR1`.
- **The same-name mark on the Contacts row and the contact page's
  title**, and **Delete contact as rust-ui-dev-02's j249 names it**,
  stand as the note of 2026-12-08 left them; this branch was not read
  for either.

*Carried from #867, by rust-ui-dev-02's account and unchanged by this
branch:* a Remove after an Accept, whose Undo writes the route's key
back. By that account it is reachable at the store alone, because the
clients show one snackbar and the Accept's Undo is released when
Remove's snackbar replaces it. This note's writer read neither the
store's path nor a test for that sentence.

With this note, of "Move of a route between two contacts with the
route-delete control in the view" both are built on the desktop and
Move is built for the command line; exit gate (a) still waits on
Android for both.

**2026-12-10, one desktop client holding two identities is taken
end to end, and every command-line verb that acts as one identity
names it.** rust-ui-dev-02's #871 (their j225, a draft; read at
4f2e8b73e, `main` at 13aea73e7 and eight work commits, the head before
this note was folded) overtakes in part the census's "Built, and no
test found that proves the gate's clause" list and the command line's
bullet of its "Not built" list (the note of 2026-12-02). Read by this
note's writer in the tree at that head; nothing was run for it, no
suite's result and no review of the head had been posted, and no
mutation was made by the reader.

*Through the desktop's window*
(`tests/desktop-e2e/tests/human_app/identities_two.rs`, six cases).
The app's profile holds its first identity, A, and one added to its
daemon, B; the window is driven over AT-SPI; a counterparty on a
second daemon is scripted through the human client's facade.

- **`source_endpoint` at the counterparty.**
  `a_message_typed_in_front_of_b_reaches_the_peer_from_b_and_one_in_front_of_a_from_a`:
  a message typed in B's conversation, B in front, is read by the
  counterparty from the client's PeerId and B's EndpointId, and one
  typed in A's after the switch back from the same PeerId and A's.
  Each Send button is found by the identity it names.
- **The switch, and a message reaching B from a route only A holds.**
  `each_identity_shows_its_own_conversations_and_contacts_across_a_switch_and_back`:
  A holds the counterparty's route as a contact and B holds another
  contact; the counterparty writes to both. In front of A the Chats
  list titles the conversation by the contact's name and Contacts
  lists A's contact and not B's; in front of B the conversation with
  the same route is titled by the short PeerId, no row carries A's
  name for it, and Contacts lists B's contact and not A's; switched
  back, A's are shown again.
- **Trust per identity at the route.**
  `a_peer_trusted_by_a_alone_is_answered_no_route_at_b_and_delivered_at_a`:
  with the counterparty in A's trusted set and not in B's, read from
  the daemon as the case's premise, its message to A is committed
  under A, and its message to B is answered
  `RemoteEndpointUnavailable` at the sender, the wire's `no_route`,
  with no row under B and no conversation in B's list. Once the peer
  is trusted for B, the sender's retry is accepted and shown in B's
  list. The trust is set over the administrative port
  (`set_endpoint_trust`), not typed in the window.
- **Remove with every kind of row.**
  `remove_of_b_takes_every_kind_of_bs_rows_and_leaves_as`: A and B
  each hold a pending message, an unread and a kept one with its read
  pair, their conversations, a contact with its route, a stored join
  and an own card, nine tables by the case's list, seeded in the
  store while the window is stopped. Remove of B, pressed and
  confirmed in the window, leaves no row under B's EndpointId and
  A's rows as they were.
- **The 64 endpoints, per identity.**
  `the_64_endpoints_of_a_peer_are_counted_for_each_identity_apart`: A
  holds 64 of the counterparty's endpoints as contacts' routes. A
  message from a 65th to both is committed under B and under A
  nowhere; B, in front, sends to that endpoint and the counterparty
  receives it; the command line acting as A is then refused a send to
  it, its output naming `endpoint-bound`.
- **A discard with two identities held.**
  `a_discard_with_two_identities_held_keeps_both_named_by_their_aliases`:
  both hold rows and a card with a name the person wrote. The store's
  key file removed and the discard confirmed, the app leases both
  again, seven tables hold no row, `own_cards` holds one row per
  identity whose name is its EndpointId, and Your identities names
  each by its alias and neither by the name written before.

*The command line.* `--endpoint` is taken by every verb that acts as
one identity and by no other; the class is one function with no
wildcard arm (`acts_as_one_identity`, `apps/human-cli/src/cli.rs`):
`status`, `conversations`, `messages`, `read`, `send`, `cancel`,
`retry`, `unkeep`, `listen`, the three channel verbs, `trust list`,
`trust allow` and `trust revoke`, the `card` verbs, `proposals` and
`proposals read`, and every `contacts` verb with `route delete` and
`route move`. With two or more identities held, such a verb that names
none is a usage error, exit 2, whose line names no identity, before
the lock, the store or any socket; with one held it acts as that one.
The `identities` verbs, `identity show`, the `store` verbs and the
`peers` verbs take no `--endpoint` and are not refused (ruled for
`trust` and `identity show` in architect-cto's REPLY 01a25cc6). The
cases: `endpoint_is_taken_by_every_verb_that_acts_as_one_identity_and_no_other`
(`src/cli.rs`) and
`a_verb_acting_as_one_identity_naming_none_is_refused_with_two_held`
(`src/main.rs`), both over one line of every verb, and as the built
binary with no daemon
`a_verb_acting_as_one_identity_naming_none_with_two_held_is_refused`
(`tests/process.rs`), which runs eight of the verbs. So of the
census's command-line bullet, "card set, card share, Accept, route
delete and trust run as the first identity alone" and "an acting
command that names no identity with two held is not refused" are
overtaken on this head. Whether §13's "every action of steps 1 to 3
from a shell with no display" is met was not read again for this note.

`identities remove` counts the identity's pending messages in one
statement with no page bound (`HumanStore::pending_counts`;
`pending_counts_are_the_identitys_own_and_unbounded_by_a_page`,
`crates/human/store/tests/identity_rows.rs`;
`the_list_counts_pending_messages_past_one_page`,
`apps/human-cli/src/identities_tests.rs`). By both cases' comments the
count was read through the paged pending read before, which refuses a
table past 256 rows.

*Not proved by this head, and carried by name to this stage's close:*

- **B's own send to a route the remote does not serve**, shown as
  `no_route` in B's window. The trust case reads the refusal at the
  counterparty's side alone. By rust-ui-dev-02's account B's own send
  to a peer B does not trust is refused locally as `UnauthorizedPeer`,
  which is not that clause; this note's writer read no test of either.
- **The trust act typed in the window** with two identities held: set
  by the command line or the administrative port in these cases.
- **A's side of the 65th endpoint** is held by a watch of three
  seconds in which no row appears under A, not by a refusal read
  where A's session answered it. The window offers no new-route
  conversation, so the bound's refusal is read through the command
  line.
- **Remove**: no case reads from a counterparty that a pending
  message is attempted no further, and the command line's
  confirmation does not say what counterparties keep; both as the
  census left them.
- **A share, an Accept and a new conversation under the identity in
  front, measured at the counterparty; the proposal consulting no
  other identity's contacts; B's Accept leaving A's contact
  unchanged.** No case of the file does any of them.
- **Android.** No file under `apps/human-android` or
  `crates/human/android-platform` changes on the branch, and no case
  here runs on a phone.

**2026-12-10 (ii), the close census read again: the exit gate against
`main` at 588a7ed18.** By architect-cto, with every lane's Stage 22
pull request merged and none open. Read, not run: three readers
dispatched by this note's writer searched the tree at that commit, one
for this section's own open statements, one for the desktop, the
shared crates, the command line and the daemon, one for Android; no
suite was run and no mutation made for it. Every result on a phone
below is the run's own record in its pull request, read there and not
repeated on a phone. As on 2026-12-02, "no test found" is a search's
answer, which the lane named confirms or corrects by naming the test.
The stage does not close on this note: it closes on the owner's
approval, each item under "Open" below being built, proved, or
carried by the owner by name.

*What this section had not marked.* It named no pull request after
#871. Two of its marks were written against heads that were not on
`main`, the window's Move (the note of 2026-12-09, a branch) and the
two-identity cases with the command line's `--endpoint` (the note of
2026-12-10, a draft): both are on `main` at this commit, by #870 and
#871, and the cases those notes name are in the tree. Three later
merges changed what the notes above say:

- **Rename on a phone** (#869): the device case
  `a_name_saved_on_an_added_identitys_page_renames_it_on_the_phone`
  passed on the Samsung A40 and on the Pixel 9a, by that pull
  request's record; the case was changed after those runs (it waits
  for the identity's row), and the changed form passed on both phones
  by rust-ui-dev-01's INFO 01a25add of 2026-12-09, a record no pull
  request carries yet. Make default passed on both in the same
  records.
- **Remove from this contact and Move on Android** (#874): the two
  cases of `tests/android-e2e/tests/contact_routes.rs` passed on both
  phones, by that pull request's record, the routes seeded by a debug
  hook; Android draws both through the shared view. So "stands whole
  for Android" in the notes of 2026-12-08 and 2026-12-09 is overtaken
  for the two acts and their Undo. No text of a row, the picker or the
  confirmation is read on a phone, and no Android form of the Move
  race hook exists.
- **The refused replacement** (#850, then #872): `KeyReplaceRefused`
  is built in the shared model and view, and held by
  `replace_on_a_degraded_store_is_refused_before_step_one`
  (`tests/desktop-e2e/tests/human_app/replacing_refused.rs`, the
  shipped desktop against the shipped daemon) and on Android by a host
  case over the real service host and a view case at a phone's width.
  "Owed on every surface, built on none" in the note of 2026-12-06
  (iii) is overtaken. On no phone.

`design/2026-12-03-channel-join-leave.md` is on `main`, and #873 built
its six changes with the command line's leave counts; the start-window
design counts the 64 endpoints for each identity. Both were open
statements above.

*Gate (a).* The administrative add, remove and set_advertise methods
are as the census of 2026-12-02 found them. Of steps 1 to 3, one thing
is not built: step 2's record that a card of the identity may have
left this device. No column or record holds it; the share-again list
is built from `conversation_index.card_shared_at` and from the pending
own-card rows, so a card row that was attempted and then cancelled
leaves nothing the list reads. It was assigned to no one. The command
line has no verb that replaces an identity, which is the design's
(`design/2026-10-24-identity-key.md` §7: "the command line makes no
key under an existing identity either") and not a gap of step 1; gate
(b)'s last clause is read with that exception from this note on.

*Gate (b), met as the gate asks.* Each by a case against the shipped
daemon or a served runtime: a message's `source_endpoint` at the
counterparty for each of two identities of one client; the title by
the short PeerId of a message reaching B from a route only A holds; no
conversation or contact of the other identity in front of one, across
a switch and back; `no_route` at the sender for B's endpoint while A's
delivers; Remove of an added identity with every kind of row, absent
on the first and on the default; the first identity turned off beside
an added one, the daemon restarted on the composed profile with the
authored entry disabled, listed as off, and turned on again; a
trusted peer's directory query listing no identity, at the first lease
and after a restart; the assertion's fail and block cases at the first
lease and at the re-lease, on the desktop's composition and on the
embedded host; an identity created unadvertised; a discard with two
identities held; an unconfigured endpoint's session refused; an
authored entry of another kind refused as no identity by the
command-line binary; the join of a channel per identity, its Leave and
the configuration's channel.

*Gate (b), held below the layer the gate names.* Built, and tested
where no daemon or no window is in the path: a client with one
identity showing no identity control, and the new conversation's "As"
line (the view on the testing backend); a card on a second endpoint of
a known PeerId making a second contact and naming the one sharing its
node (the store); the two statements of what identities of one node
share (the model and the view; the settings statement's words are
asserted by no case); Remove's confirmation saying what counterparties
keep (the model's text, read by no case through the window); the
desktop offering an authored entry as no identity (a unit case); the
replacement of an added identity and Finish replacing (the roster and
the view; the first identity's replacement is taken through the
window).

*Open: gate (b) clauses, by name, with no test found.* (Overtaken by
#877 on `main` at 03af0a383: each item has a case, with the limits the
note of 2026-12-11 below states.)

- A share, an Accept and a new conversation run under the identity in
  front and no other, with two identities held, measured at the
  counterparty. The one card case at a counterparty has a sender
  holding one keyed identity.
- The proposal consulting no other identity's contacts, and B's Accept
  on a route only A holds creating B's own contact with A's unchanged.
- No screen in front of one identity showing the other's card.
- The add refused at the profile's 64-endpoint bound, through a client
  against a daemon (the daemon's side and the model each hold their
  half; the note of 2026-11-27 said the same).
- Remove: a pending message attempted no further, read from a
  counterparty.
- B's own send to a route the remote does not serve, shown in B's
  window; the trust act typed in the window with two identities held.
- The command line: `identities remove`'s confirmation says nothing of
  what counterparties keep (`apps/human-cli/src/identities.rs`), which
  the gate's Remove clause asks of the one confirmation; and
  `identities rename` is run by no case as the built binary or against
  a daemon.

*Open: Android on a phone.* (Overtaken in part by #885 on `main` at
fe77c9ade: the notification cases, the Pixel's cases and the two
counterparty cases have runs, and the rest stands; the note of
2026-12-11 (iii) below says which.) Built and host-tested for every
act of step 3; what no phone has shown, by the records read:

- The switch: `the_switch_to_the_added_identity_and_back_is_taken_on_every_acting_screen`
  has run on neither phone.
- The lock screen's one entry: its draw has been observed on no phone.
  The notification cases read the posted records, on the A40 alone;
  by rust-ui-dev-01's account of the same day (REPLY 01a2607a) their
  last runs there were on builds made before the relay's last change
  (fdeef3ebd), so the relay as `main` holds it has run on no phone.
  The two lock-screen settings variants wait on the owner's word for
  that change of a phone's settings.
- The Pixel 9a: Turn off, Make default and four of the five channel
  cases, the Remove of the identity that joined among them, passed
  there on 2026-12-07 (rust-ui-dev-01's INFO 01a24dab, the app's code
  at ea0d61dbc; a record no pull request carries yet). No record
  there of the Remove case that reads the key file, the overlay entry
  and the Keystore alias, of either replacement, of the chats-menu
  case, which needs the first identity held alone, or of any
  notification case.
- A replacement stopped by the service's end, the refused replacement,
  and "after a Save of a name, Replace shows": host cases, on no
  phone. The first two are reached on the host through a hold and a
  seam the APK does not build, so a phone's run of either needs a new
  debug hook; none is asked for, and they go to the owner as carried.
- A share, an Accept or a new conversation with two identities held
  and a counterparty: no Android case, on the host or on a phone.
- A run of the earlier device cases at a Stage 22 head: none recorded;
  the note of 2026-12-06 (ii) asks the release's device run at
  c7ac04022 or later.

*Not clauses of the gate, standing as the notes above carry them, and
restated here so the closing record can name each:* C-06, the rendered
relayed-path indicator on the Android to desktop path; TalkBack, which
waits on the accessibility tree; the migration notice on a phone, with
the desktop's reading order and its two hooked cases; Copy PeerId in
Move's confirmation, which the note of 2026-12-08 left to the owner;
the route mark between two one-route contacts on one PeerId; the six
`#[ignore]` Move race cases, run by no suite (as this was written;
an advisory CI job runs them from #889, the note of 2026-12-11 (iii));
the limits carried by
name (identities against `ipc.max_clients`, a pending row removed
behind a live client, the copy that tells of no skipped route); the
review carries of #830 and #838; the Join, Leave and command-line
texts awaiting ux-designer's placement and language-culture's read;
and every "not verified" of the pre-cut record (the note of 2026-12-03
(iv)).

*The lanes' answers and the owner's word, the same day.*
rust-ui-dev-02 confirmed each of the seven desktop and command-line
items as standing and reachable and took them all (REPLY
01a26084-930f, their j262): cases against the shipped daemon for each,
the bound through `identities create` on a profile filled to 64, the
counterparties-keep line added to `identities remove`'s listing, and
`identities rename` run as the binary. The clause that a removed
identity's pending message is attempted no further is held there by a
bounded wait at the counterparty, which their pull request names as
its limit. rust-ui-dev-01 took the phones (REPLY 01a2607a-7caa, their
j376): one run record for the runs their messages alone held, the
notification cases and the Remove case on both phones on `main`'s
relay, the switch case, and new cases of a share, an Accept and a new
conversation with two identities held, against a daemon on the host as
the counterparty.

Asked what is carried by name past the close, the owner answered "do
as you recommend" (in session, to architect-cto). So the clauses under
the two "Open" lists above are built or proved before the stage
closes, and these are **carried by name, the owner's word of
2026-12-10**: step 2's record that a card may have left this device;
a replacement stopped by the service's end and the refused
replacement on a phone, which stay host cases (no debug hook is added
to the APK for them); and each item of the paragraph "Not clauses of
the gate" above. For the Pixel 9a the owner gave two words, on a
question naming each act: the removal of the four identities the
lane's cases added there on 2026-12-03, and the first-identity
replacement case's move of that identity's key file. Not given, and
so not done: a change of a phone's lock-screen or notification
settings, which leaves the lock screen's draw observed on no phone,
and the replacement of the owner's profile for the earlier device
cases, which is the release's device run after the cut. The lock
screen's draw is put to the owner again in the closing record, as
carried or as a run with the owner at the phone.

**2026-12-11, the desktop and command-line clauses of gate (b) on
`main`.** rust-ui-dev-02's cases for the seven items of the first
"Open" list above landed with #877 (on `main` at 03af0a383; their
REPLY 01a26522-f119). Read by architect-cto's reader at 7e1ffc0ff, the
names, the `#[ignore]` and the CI wiring read again by this note's
writer; read, not run. Each case below but one drives the built
desktop client over its window, or the built `human` binary, against
the shipped daemon; the one,
`the_list_says_what_the_people_who_saved_the_identity_still_have`, is
a unit case of the command-line client's listing, with no binary and
no daemon. Where a case has a counterparty (the five cases of
`identities_acts.rs` and the Remove), that is the client's own facade
on a second daemon; the route-unavailable
case has a second daemon and no facade on it; the trust act and the
three command-line cases run against one daemon, with no
counterparty. The first "Open" list is overtaken by these marks; what each
case does not observe is stated beside it and goes to the closing
record.

- **A share and a new conversation under the identity in front,
  measured at the counterparty:**
  `a_card_shared_in_front_of_b_reaches_the_peer_from_b_and_one_in_front_of_a_from_a`
  and
  `a_new_conversation_in_front_of_b_speaks_from_b_and_one_in_front_of_a_from_a`
  (`tests/desktop-e2e/tests/human_app/identities_acts.rs`), each
  reading the source endpoint the counterparty was handed. **An
  Accept:** `accept_in_front_of_b_writes_bs_contact_and_in_front_of_a_as`,
  read in the store, an Accept sending nothing a counterparty could
  measure.
- **B's Accept on a route only A holds, A's unchanged, no other
  identity's contact consulted:**
  `a_card_to_b_on_a_route_only_a_holds_creates_bs_contact_and_leaves_as`.
  A's contact and route rows are compared whole before and after;
  "consulted" is observed as the proposal offering to create and
  naming nothing of A's, not at the lookup. The card arrives on the
  route A holds; the second endpoint of a known PeerId stays the
  store's case, as the note above has it.
- **No screen in front of one showing the other's card:**
  `bs_card_page_and_share_sheet_never_show_as_name_or_photo_across_a_switch`,
  on two screens, B's own-card page and B's share sheet. No other
  screen is read for A's card; conversations and contacts across a
  switch are the earlier case's.
- **The add refused at the profile's 64-endpoint bound:**
  `identities_create_at_the_endpoint_bound_ends_limit_and_writes_nothing`
  (`tests/desktop-e2e/tests/human_cli.rs`), the binary's `identities
  create` against a daemon filled to the bound, ending `limit` with no
  endpoint, key file or pending-add record left. The desktop's add
  form is not run at the bound.
- **Remove, a pending message attempted no further, read from a
  counterparty:**
  `a_pending_message_of_a_removed_identity_never_reaches_a_live_peer_within_the_wait`
  (`identities_remove_live.rs`). It is `#[ignore]` and needs the
  client built with `test-hooks`, which no CI step builds or runs, so
  it is green on `main` in no suite: the lane ran it by hand. Its
  absence is a 10 s wait, and that the wait would see a send was
  measured once by hand, by no case in the tree. It stands with the
  six `#[ignore]` Move race cases of the paragraph "Not clauses of the
  gate", except that this one is a clause of the gate, so the owner is
  asked in the closing record whether it is carried so or a hooked
  build is asked of devex-tooling for CI. (Overtaken the same day: the
  owner carried it, and #889's advisory job runs it; the notes of
  2026-12-11 (ii) and (iii).)
- **B's own send to a route the remote does not serve, in B's
  window:**
  `bs_message_to_a_route_the_peer_does_not_serve_is_told_route_unavailable`,
  which reads the row's waiting text for a peer reached that could
  not accept, and so infers the remote's `no_route` from the label.
  **The trust act typed in the window:**
  `a_trust_act_pressed_in_front_of_b_is_written_to_bs_set_and_not_as`,
  the two sets read from the daemon; an allow only.
- **The command line:** `identities remove`'s listing now says what
  the people who saved the identity still have, in the text and as
  `others_still_have` under `--json`, held by
  `the_list_says_what_the_people_who_saved_the_identity_still_have`
  and through the binary by
  `an_identity_is_created_listed_refused_while_default_and_removed`;
  the words are the desktop confirmation's, not the gate's "keep the
  contact they accepted on the removed route", which they say in the
  person's terms. `identities rename` runs as the binary against a
  daemon in
  `identities_rename_sets_the_alias_and_card_name_on_the_daemon_and_is_refused_a_taken_alias`.

None of these runs on Android. The phone items of the second "Open"
list are rust-ui-dev-01's #885, open as this note is written; their
marks follow its merge.

**2026-12-11 (ii), carried by name on the owner's word of this day.**
Put to the owner in session by architect-cto as five items, each with
its recommendation, and answered "go as you suggest". None is closed
by this; each is named again in the closing record.

- The Remove clause's "attempted no further", read from a
  counterparty: carried beside the six `#[ignore]` Move race cases, its
  case being in the tree, run by hand by its lane and by no suite. A
  CI step that builds the client with `test-hooks` and runs the seven
  is asked of devex-tooling, for after the close. (Built before it:
  #889, the note of 2026-12-11 (iii).)
- The lock screen's one entry, its draw observed on no phone. The
  question offered it as carried or as a run with the owner at the
  phone and named neither as the recommendation; it is recorded here
  as carried, no word for a change of a phone's lock-screen settings
  having been given, and the closing record asks it again in those
  words.
- The switch on a phone,
  `the_switch_to_the_added_identity_and_back_is_taken_on_every_acting_screen`:
  it failed on the Pixel 9a from a fault in the case (a Chats row's
  handle is not kept across a switch) and is held on both phones by
  architect-cto until it reaches its conversation under the first
  identity leaving no contact there; its redesign is a later branch of
  rust-ui-dev-01's. The host cases of the switch stand.
- The dismissed case's swipe: proved on the Samsung A40, not taken by
  the Pixel 9a's system surface, and carried as that device's gap.
- ADR-0034 rule 7: `v0.5.0` composes Kademlia from an entry stating
  `enabled: true` alone, as every release before it; the gate stays
  undecided (§22's note of this day).

**2026-12-11 (iii), the phone clauses after #885, and the hooked cases
in CI.** rust-ui-dev-01's #885 is on `main` at fe77c9ade and answers
the second "Open" list of the note of 2026-12-10 (ii). Read by
architect-cto from that pull request's body, from
`apps/human-android/device-runs/2026-12-10-stage-22-phones.md` and
from the lane's messages of this day (REQUEST 01a266de-9097, INFO
01a266de-d433 as corrected by 01a266df-8a14); the case names and the
relay's code were read again at fe77c9ade. Read, not run: no phone was
touched for this note. The phones are the Pixel 9a (API 37) and the
Samsung A40 (API 30). The run record in the tree ends at the runs of
2026-12-10; the runs after them are the lane's messages alone until
its next branch carries them, and each is marked so below.

- **The notice relay.** Every notification the relay posts is
  enqueued at least 250 ms after its previous enqueue, across plans
  and identities (`NetworkService.kt`, `spaced`, 98c252d1b), which
  keeps its own posts under the platform's rate of five a second for
  a package. Before it the Pixel shed a summary at a rate it logged as
  5.21 (run 1). After it
  `several_identities_posting_at_once_shed_no_update` passed on both
  phones (run 3). The case shows no update shed; no case measures the
  spacing, and the two posts outside the relay (the network-off notice
  and the foreground service's own) are not spaced, with no
  measurement of whether one pushes a relay post over the rate.
- **The notification cases on `main`'s relay.** With the relay as #840
  merged it and the spacing, on both phones (runs 3 and 6): the one
  identity held alone naming none, each identity with news, the
  dismissed last notification, the opening from the shade and the
  arrival while the service is recreated. The dismissed child's
  identity staying dismissed passed on the A40 and is carried on the
  Pixel (the note of 2026-12-11 (ii)). **Not passing on either
  phone:** `a_post_that_does_not_alert_stays_silent_...`. Its two
  alert windows pass on both; the case then fails in its clean-up,
  where the cards page loses its first focus to the menu item that
  opened it after an endpoint-list answer. That is a defect of the
  client's focus, rust-ui-dev-01's j378, and it goes to the closing
  record by name. On the Pixel the alert is read from the platform's
  `notification_alert` records, on the A40 from One UI's flash line.
- **Remove on a phone.** The Remove case of `identity_change.rs`
  passed on the Pixel in run 1, its first record there, and on both
  phones on the spaced build (run 3); before these runs the A40 alone
  had a record of it (#840).
- **The Pixel 9a.** After the removal of the identities earlier cases
  had left there (the owner's word (a) of 2026-12-10; nine removed,
  the first untouched), the chats-menu case and both replacements
  passed (run 2). The first identity's key file was at the same path,
  size and date after its replacement case as before it (word (b)).
- **A share and a new conversation with two identities held, at a
  counterparty.**
  `a_card_shared_from_the_case_identity_reaches_the_host_as_that_identity_alone`
  and
  `a_new_conversation_started_in_front_of_the_case_identity_speaks_as_it_at_the_host`
  (`tests/android-e2e/tests/identity_counterparty.rs`), the
  counterparty a daemon on the host reading the source endpoint it was
  handed, and the first identity's trust list, contacts and Chats read
  the same before and after. Both passed on the Pixel at b2e06c87c
  and at ad70b558b, and on the A40 before the review's fixes and not
  since; the case files changed again after ad70b558b, so neither
  phone ran them as merged (the lane's REPLY 01a266eb-1743 confirms
  both). These runs are in the lane's messages and the pull request's
  body; their record is written (5608ab12d, on the lane's branch) and
  not on `main`. The
  Accept under an added identity is proved on the desktop (the note
  of 2026-12-11) and run on no phone.
- **The switch on a phone** stayed, as this note was written, as the
  note of 2026-12-11 (ii) had it; the restatement of 2026-12-13 below
  says what changed. From #885 the case also refused to start under an identity that
  already held a contact, before it made anything, so on a phone
  whose first identity held contacts it did not run. (Changed with
  #903, 35a820b1e: the case makes its conversations from a plain text
  and acts on no Contacts row, so that refusal is gone; it reads each
  identity's Chats, Contacts and Trust before and after and fails if
  they differ. As this note was written it had run on no phone since
  that change, by the lane's OBSERVATION 01a26f22-72d2. Restated
  2026-12-13, read by architect-cto from
  `apps/human-android/device-runs/2026-12-10-stage-22-phones.md` on
  `main` at f73b83aa3, read and not run: the case passed on the Pixel
  9a at 1d1198688, #903's head after its third review round (by `git
  diff 1d1198688..67d9ab35c`, and not by that record, the four commits
  after it to the merged head change the record alone), as that file's
  run 17, each identity's Chats, Contacts and Trust reading as before.
  Its reads do not show
  that the host cannot deliver the plain text twice, and the added
  identity's Chats were not read again after its own read, so a later
  delivery under it would not have been seen. As restated the case
  had run on no A40: the phone could not be reached after run 17, and
  the case was carried there by name.)
- **Unchanged from the census:** the lock screen's draw, on no phone;
  the replacement stopped by the service's end, the refused
  replacement and "after a Save of a name, Replace shows", host cases;
  the earlier device cases (`human_chat`, `paths`, `app_lifecycle`) at
  a Stage 22 head, which is the release's device run after the cut.

*What the runs left on the phones, for the closing record.* The
Pixel's first identity keeps one `conversation_index` row and its
read-pair row with the host daemon from the switch case's failed run,
listed nowhere: the decided retention (STATE.md, A 2026-10-27 (ii): no
operation takes an index row away; Remove of the identity or a discard
does), not a gap. The paste that adds the host overwrote whatever each
phone's clipboard held, if anything, and did not put it back where the
test code could not read it.

*The hooked desktop cases run in CI.* devex-tooling's #889 (on `main`
at af5f2f124) added the job `desktop hooked cases`: it builds the
desktop client with `test-hooks` and runs the six Move race cases and
`a_pending_message_of_a_removed_identity_never_reaches_a_live_peer_within_the_wait`.
It is advisory: the ruleset does not require it, and a red there
blocks no merge until the owner's word adds it. It was green on #889's
merge and on `main` at fe77c9ade. So the Remove clause's "attempted no
further" and the six race cases are no longer run by no suite, which
overtakes that statement in the notes of 2026-12-10 (ii) and
2026-12-11; the Remove clause stays carried by name, its case's
absence being a 10 s wait. The two hooked cases of the migration
notice need `ui-trace` as well and are not in that job.

**2026-12-11 (iv), the pre-cut record read again.** The draft of
2026-12-03 (iv) read `v0.4.0..9ad466662`. Read again by architect-cto
on `9ad466662..f0b6822ea` (`main` this day; 1,080 commits, 198 of them
merges; `v0.4.0..f0b6822ea` is 3,049 commits, 553 merges), the same
diff of the public surfaces and nothing run. This note adds to the
draft and does not complete it: the completion is owed with the
version commit, on whatever lands between this reading and that one.

- **The human store is at schema 18, not 16** (`schema.rs`). 17 adds
  the second mark of a replacement's record and 18 creates
  `channel_joins` empty; neither discards or rewrites a row
  (`a_v16_store_gains_the_second_mark_unset_and_keeps_its_records`,
  `a_v17_store_opens_at_the_current_version_with_an_empty_join_table_and_every_row_kept`,
  the test's name since #931, which took the store to 19 after this
  reading).
  What a `v0.4.0` store loses is still the migration to 14 alone, and
  a `v0.4.0` build refuses a store written at 18 as it would one
  at 16.
- **Local IPC is still major 3, minor 0.** Two texts of `LOCAL-IPC.md`
  changed with their code, neither a new method or member: a request
  holding the JSON library's reserved member name is a frame the
  daemon cannot read (A 2026-12-07), and a `set_enabled` of the value
  in effect is answered `ok` with nothing written. `TRANSPORT.md`'s
  EndpointId grammar now states the derived name.
- **No change under `architecture/contracts/schemas/` or `fixtures/`**
  between the two readings; the draft's counts stand.
- **The wire is as the draft has it:** `/interweave/direct/3.0.0` and
  `/interweave/endpoints/2.0.0`. Under `crates/`, `direct/2.0.0` is
  still spelled in four places, each in a test: two in
  `crates/api/discovery-api` as an accepted protocol id, read as test
  data; one in `crates/discovery/cache` as an id of another family
  that the Kademlia protocol parse refuses; and one in
  `crates/config/profile-config` in a list of values the parse
  refuses. Under `tests/` the interoperability and contract suites
  spell it on purpose, for the refusal.
- **What is new for a person since the draft**, which the notes name
  beside the breaks: an identity is turned off and on, replaced,
  renamed and made the default; a channel is joined and left per
  identity; a route is moved between contacts or removed from one;
  on Android an identity is added and removed and a notification
  names the identity it arrived on.
- **Unchanged and still not verified:** each item of the draft's "Not
  verified" paragraph. `tools/ci/previous-builds.txt` still holds the
  Stage 13 build alone, so no published release is run against
  `main`, and whether a `v0.4.0` node and a `main` node exchange a
  broadcast is unmeasured; it stays owed with the version commit.
  The workspace is at 0.4.0 and the APK's `versionCode` at 4.

**2026-12-12, the pre-cut record completed with the version commit.**
The stage closed this day on the owner's word (the record below, on
`main` at 7b353fd90), and the version commit is 6a92de024,
p2p-network-dev-01's, on that `main`: the workspace at 0.5.0, the
APK's `versionCode` at 5. This note completes the draft of 2026-12-03
(iv) as the note of 2026-12-11 (iv) left it, and lands with that
commit. Read by architect-cto on `f0b6822ea..7b353fd90` (68 commits,
16 of them merges; `v0.4.0..7b353fd90` is 3,117 commits, 569 merges),
the same diff of the public surfaces; and from p2p-network-dev-01's
run of the published `v0.4.0` archive against a build of 6a92de024
(`packaging/linux/evidence/2026-12-12-v0.4.0-and-main-broadcast.md`;
REPLY 01a269be-1304), a run of theirs and none of this note's, each
cause it names read here in the tree at both commits.

- **Nothing of the draft's breaks moved between the last reading and
  the version commit.** No file under `architecture/contracts/` or
  `fixtures/` changed, the human store is at schema 18 and local IPC
  at major 3, minor 0. What landed is the stage's close, the hooked
  cases and their test hooks, the two-NAT hole-punch case and the
  status value `stage-23-none-open`.
- **Broadcast between a `v0.4.0` node and a `v0.5.0` node, measured.**
  The transport carries it both ways: each build's bridge joined one
  channel and received the other's post, with nothing counted lost,
  beside a control of each build against itself. The topic and the
  `BroadcastMessageV1` frame are the same in both.
- **The human clients of the two versions show none of each other's
  channel posts**, and that is the notes' third break. Each post
  reads `published` at its sender and neither side shows an error. A
  human client of either build writes `from_endpoint` in every post
  (`crates/human/app-core/src/facade.rs`), and each build reads the
  other's value as a malformed envelope, which HUMAN-CHAT.md stores
  and shows nothing of: `main` reads the member off the wire as a
  derived id and `v0.4.0` wrote the label `human`; `v0.4.0` reads it
  by the label grammar, whose first character is a lowercase letter,
  which a derived id is not. The run pinned it to that member: the
  same post without it was shown both ways. A bridge of either build
  forwards the other's post as the envelope's text. HUMAN-CHAT.md is
  not changed for it: a stored row's label reads as absent and one
  off the wire stays malformed
  (`a_stored_label_reads_as_absent_and_off_the_wire_is_malformed`),
  ADR-0067 being a clean break; reading a label on a channel post as
  absent would show `v0.4.0`'s posts to `v0.5.0` and never the
  reverse, and is put to the owner with the tag as a choice not
  taken.
- **A person's trust act and broadcast, read and not run.** In
  `v0.4.0` the client's allow and revoke wrote the node's overlay,
  which was also the set of authorized publishers. From `v0.5.0` the
  act writes the identity's set, and broadcast admission reads the
  operator's list (ENDPOINTS.md, "Broadcast admission, subscription
  and the ingress bucket stay the node's"; `broadcast.rs`,
  `adopt_trust`). What a person allowed or revoked before the update
  carries, the overlay being untouched; a peer allowed in an identity
  after it is no publisher until the operator's list names it, and
  one revoked in an identity stays a publisher while that list holds
  it. The notes say so beside the breaks.
- **The two nodes connect and stay connected.** Direct and the
  endpoint directory are refused at protocol negotiation, not at the
  connection.
- **The update in place on a host, run once by them:** the daemon of
  6a92de024 on a copy of the `v0.4.0` profile is refused
  `EndpointIdNotDerived`, naming `transportctl endpoint adopt`; after
  the adopt and the entry rewritten by hand it starts under the same
  PeerId, and the human client opens the store with its two channel
  posts unread. The store held no direct conversation, so the
  migration's discard and its count were not exercised by that run.

*Of the draft's "Not verified" paragraph:* the published `v0.4.0`
binary against the version commit is run on broadcast (above), by
hand, once, on one host and between two nodes; on direct it is still
read from the matrix's case and not run. Not verified still: a mesh
of more than two nodes or a relayed path between the two versions;
the desktop client and Android on the channel break, which post and
parse through the same code; the archive's minisign signature in that
run; the 12 files changed under the other fixture directories; the
profile-format marker. `tools/ci/previous-builds.txt` holds the
Stage 13 build alone: the matrix's old side builds the daemon and
`transportctl`, and a broadcast row across the break needs a client
program of the old build; a row for it is p2p-network-dev's follow-up
after the cut, if asked.

*What the notes say first,* replacing the draft's paragraph of that
name: the nodes of one deployment are updated together, because a
`v0.4.0` node and a `v0.5.0` node exchange no direct message and no
endpoint-directory query, and their human clients show none of each
other's channel posts while each sender reads `published`; the update
discards the messages and proposals the draft names; and from this
release a person's allow or revoke no longer changes who may publish
on a channel.

*Owed now, in order:* the tag, the owner's act by hand under ADR-0066,
on `main` once this commit's pull request is on it; then the draft's
"Owed after it" as written, the page read against its checksums and
signatures and the Android update in place on the test phone.

### Record

**Met (the closing record, written 2026-12-11).** Stage 22 closes on
the owner's word, given on the arming of the pull request that lands
this record, which is its approval on record, as Stage 20's was. It
opened on 2026-11-19 beside Stages 18 and 19 and was the one stage
open from their close on 2026-11-21. It added no crate. Written by
architect-cto from the census notes above (2026-12-02, 2026-12-10
(ii), 2026-12-11 and its (ii) and (iii)) and from a reader's search of
`main` at f0b6822ea, every case name below found in the tree at that
commit by name; read, not run, for this record. A phone's case is
`#[ignore]`d and its result is its run's own record.

*Gate (a).* Steps 1 to 4 are on `main`, with one thing of step 2
carried (below). The administrative add, remove and set_advertise
methods are in `LOCAL-IPC.md` (IPC 3.0) and held on a served runtime
by `crates/transport/composition/tests/endpoint_set.rs`
(`an_add_is_leasable_at_once_and_after_a_restart`,
`the_sixty_fifth_endpoint_is_refused_bound`,
`a_remove_revokes_the_lease_and_closes_only_the_peer_it_held`,
`set_advertise_is_in_the_directory_before_it_answers` among its
cases) and over the admin socket by `tests/support/tests/served_runtime.rs`
(`a_failed_publish_answers_set_advertise_with_an_error_over_the_admin_socket`,
`a_held_publish_holds_the_answer_and_the_lease_is_read_during_it`).
The error-contract matrix holds no row for the three methods' own
refusals; that is stated here as a limit.

*Gate (b), met as the gate asks:* by the built desktop client over
its window, or the built `human` binary, against the shipped daemon,
or by a served runtime where the clause is the daemon's. The desktop
cases are under `tests/desktop-e2e/tests/human_app/`.

- **A conversation's identity at the counterparty, and the act under
  the identity in front:**
  `a_message_typed_in_front_of_b_reaches_the_peer_from_b_and_one_in_front_of_a_from_a`
  (`identities_two.rs`);
  `a_card_shared_in_front_of_b_reaches_the_peer_from_b_and_one_in_front_of_a_from_a`,
  `a_new_conversation_in_front_of_b_speaks_from_b_and_one_in_front_of_a_from_a`
  and `accept_in_front_of_b_writes_bs_contact_and_in_front_of_a_as`
  (`identities_acts.rs`), the Accept read in the store.
- **Nothing of the other identity in front of one, and the title by
  the short PeerId of a message from a route only A holds:**
  `each_identity_shows_its_own_conversations_and_contacts_across_a_switch_and_back`
  (`identities_two.rs`) and
  `bs_card_page_and_share_sheet_never_show_as_name_or_photo_across_a_switch`
  (`identities_acts.rs`), the card read on those two screens.
- **B's Accept on a route only A holds, A's unchanged:**
  `a_card_to_b_on_a_route_only_a_holds_creates_bs_contact_and_leaves_as`
  (`identities_acts.rs`). That no other identity's contact is
  consulted is observed as the proposal naming nothing of A's, not at
  the lookup.
- **`no_route` for B while A's delivers:**
  `a_peer_trusted_by_a_alone_is_answered_no_route_at_b_and_delivered_at_a`
  (`identities_two.rs`). B's own send to a route the remote does not
  serve, in B's window:
  `bs_message_to_a_route_the_peer_does_not_serve_is_told_route_unavailable`
  (`identities_remove_live.rs`), which infers the remote's `no_route`
  from the row's label. The trust act with two identities held:
  `a_trust_act_pressed_in_front_of_b_is_written_to_bs_set_and_not_as`
  (the same file), an allow only.
- **Remove:** `remove_of_b_takes_every_kind_of_bs_rows_and_leaves_as`
  (`identities_two.rs`),
  `remove_takes_the_endpoint_its_trust_set_its_key_and_every_row` and
  `remove_is_offered_on_neither_the_first_nor_the_default`
  (`removing.rs`).
- **The first identity turned off, never removed, listed as off, the
  daemon restarted on the composed profile:**
  `turn_off_the_first_identity_once_another_is_on` (`turning_off.rs`),
  with `the_first_identity_is_turned_off_beside_an_added_one`
  (`crates/transport/embedded/tests/host.rs`).
- **Advertise:** created off by
  `an_added_identity_is_leased_unadvertised_beside_the_first`
  (`identities.rs`); a trusted peer's query listing no identity at
  the first lease and after a restart by
  `a_trusted_peer_is_listed_no_unadvertised_identity_while_leased` and
  `a_trusted_peer_is_listed_no_identity_after_a_restart`
  (`served_runtime.rs`) and by the two cases of
  `apps/human-desktop/tests/hiding_directory.rs`; the assertion's
  fail and block cases at the first lease and at the re-lease by the
  six cases of `apps/human-desktop/tests/hiding_served.rs` and, for
  the embedded host, of `tests/android-e2e/tests/advertise_assertion.rs`,
  whose seventh is
  `the_delta_on_an_existing_profile_turns_human_off_in_the_overlay_and_leaves_config_yaml`.
- **A discard:**
  `a_discard_with_two_identities_held_keeps_both_named_by_their_aliases`
  (`identities_two.rs`).
- **An unconfigured endpoint's session refused:**
  `item_4_local_refusals_map_exactly`, over IPC, embedded and in
  process (`tests/local-client-conformance`).
- **The add refused at the 64-endpoint bound, by name:**
  `identities_create_at_the_endpoint_bound_ends_limit_and_writes_nothing`
  (`tests/desktop-e2e/tests/human_cli.rs`), with
  `the_sixty_fifth_endpoint_is_refused_bound` on the daemon's side.
- **Every act from the command line with no display:** the cases of
  `human_cli.rs`, among them
  `an_identity_is_created_listed_refused_while_default_and_removed`,
  `identities_rename_sets_the_alias_and_card_name_on_the_daemon_and_is_refused_a_taken_alias`,
  `identities_disable_turns_the_first_off_once_another_is_the_default`
  and `listen_with_endpoint_leases_the_one_named`; an authored entry
  refused as no identity by
  `identity_show_names_any_identity_held_and_a_list_is_judged_before_any_daemon`,
  which runs the built binary with no daemon, the refusal being judged
  before one is reached.
  The command line replaces no identity, which is the design's (the
  note of 2026-12-10 (ii)).

*Gate (b), held below the layer the gate names.* Built, and tested
where no daemon or no window is in the path, each limit stated in the
census: no identity control with one identity and the "As" line
(`with_one_identity_nothing_of_the_switch_is_shown`,
`the_as_line_and_send_as_follow_the_identity_in_front`, the view); a
card on a second endpoint of a known PeerId
(`a_card_on_another_route_of_a_known_peer_id_makes_its_own_contact_and_names_the_one_sharing_its_node`,
the store); one route of a PeerId in a contact
(`a_contact_holds_at_most_one_route_per_peer_id`, the store); what
identities of one node share (the model and the view; the settings
statement's words are asserted by no case); Remove's confirmation
(`the_dialog_lists_what_goes_in_the_designs_order_with_the_key_and_what_others_keep`,
the model); the desktop offering an authored entry as no identity
(`a_second_authored_human_entry_is_not_held`); the notification
naming its identity, opening to it, and the lock screen's one entry
naming none (`a_notification_names_its_identity_as_sub_text`,
`a_notification_of_no_one_identity_switches_only_to_the_one_with_news`,
`the_lock_screen_entry_is_one_and_names_nothing`, the model; on
Android the notice plan's unit cases).

*Built beyond the gate's clauses, on the owner's word of 2026-12-03
("Build"):* the replacement of an identity
(`replacing_the_first_identity_turns_it_off_and_turn_on_brings_it_back`,
`replace_on_a_degraded_store_is_refused_before_step_one`); the join of
a channel per identity and its Leave
(`a_join_under_b_is_bs_alone_and_b_joins_it_again_after_a_restart`,
`the_configurations_channel_is_the_first_identitys_with_no_leave`);
Remove from this contact and Move
(`a_move_lands_on_the_target_page_and_its_undo_restores_the_source`);
rename and Make default.

*On the phones* (Pixel 9a, API 37; Samsung A40, API 30), by the run
records the notes above name and by no run of this record's: Add,
Remove, Turn off, Make default, rename, both replacements, the join
and Leave of a channel, Remove from this contact and Move, a card and
a new conversation from an added identity read at a host daemon, and
the notification cases, with the two exceptions carried below. No TalkBack pass: the accessibility
tree is not built.

**Carried by name.** None is met by this close; each stays with the
lane named or with the owner.

- **On the owner's word of 2026-12-10:** step 2's record that a card
  of the identity may have left this device, assigned to no one; a
  replacement stopped by the service's end and the refused
  replacement on a phone, which stay host cases; and each item of
  that census's paragraph "Not clauses of the gate": C-06, TalkBack,
  the migration notice on a phone with the desktop's reading order
  and its two hooked cases, Copy PeerId in Move's confirmation, the
  route mark between two one-route contacts of one PeerId, the six
  `#[ignore]` Move race cases (the next item says where they run), the
  limits
  carried by name there, the review carries of #830 and #838, the
  Join, Leave and command-line texts awaiting their placement and
  their language read, and every "not verified" of the pre-cut
  record.
- **On the owner's word of 2026-12-11:** the Remove clause's
  "attempted no further", whose case is a 10 s wait at a counterparty
  (that the wait would see a send was measured once by hand, by no
  case in the tree) and runs, with the six Move race cases, in the advisory job
  `desktop hooked cases` and in no required one; the switch on a
  phone, held on both until its case is redesigned (rust-ui-dev-01);
  the dismissed child's swipe on the Pixel 9a, proved on the A40;
  ADR-0034 rule 7's gate, undecided, `v0.5.0` composing Kademlia from
  an entry stating `enabled: true` alone.
- **Put to the owner with this record:** the lock screen's one entry,
  its draw observed on no phone, no word for a change of a phone's
  lock-screen settings having been given; and
  `a_post_that_does_not_alert_stays_silent_...`, passing on neither
  phone: its alert windows pass and its clean-up fails on a focus
  defect of the client's cards page (rust-ui-dev-01's j378).
- **Limits of what was proved:** the two counterparty cases on a
  phone ran before their last changes and not as merged, and the
  Accept under an added identity ran on no phone; the earlier device
  cases (`human_chat`, `paths`, `app_lifecycle`) ran at no Stage 22
  head and are the release's device run; the desktop's add form is
  not run at the bound; the relay's spacing is measured by no case.
  The Pixel's first identity keeps one index row and its read-pair
  row with a host daemon from a failed run, the decided retention,
  and both phones' clipboards were overwritten by the paste that adds
  the host.

With this close no stage is open (§26). The next release, `v0.5.0`,
is cut from here: the notes of 2026-12-03 (iv) and 2026-12-11 (iv)
say what is owed before and after the tag.

**2026-12-13, `v0.5.0` is released: the record after the tag.** The
fifth release is the owner's tag on bdb6095d0, `main` after #895's
merge, made by hand under ADR-0066 on 2026-12-13 at 03:18Z. The
version commit is p2p-network-dev-01's 6a92de024, which reached
`main` with #896's merge (7b0b851ae) together with the note of
2026-12-12 above and
`packaging/linux/evidence/2026-12-12-v0.4.0-and-main-broadcast.md`;
after that merge `main` took #897 and #895. From the version commit
to the tag no file under `architecture/contracts/` or `fixtures/`
changed. #895 carries the
circuit dial's wait for the relay's Identify, built and timed over
real sockets and read in no run of the daemons (`DCUTR.md` §2), and
the tag waited for it on the owner's word of 2026-12-12.

*Read by architect-cto after the tag, each a command's result and not
a reading of the page alone:*

- the tag:
  `tools/ci/release_verify_tag.sh v0.5.0 bdb6095d0ca4e89161c90a091051bccb61cdd98f`
  exited 0, the signer the pin's `[tag] fingerprint`;
- the run, 49060862134: `release tag`, the archive's build, the
  archive run at glibc 2.35, the APK's build, `release apk signing`
  after the owner's approval of the `release` environment, and
  `publish the release`, all six passed at the first attempt;
- the page, "InterWeave 0.5.0", published 2026-12-13 at 06:19Z, not a
  draft: the APK `interweave-0.5.0-arm64-v8a.apk`, the Linux archive
  with its `.minisig`, the `.sha256` of each with the archive's own
  `.minisig`, and the Android notices file with its `.sha256`;
- the three `.sha256` files check their files; both `.minisig` verify
  under `packaging/release-keys.toml`'s archive key on `main`; the
  provenance attestation verifies for the archive and for the APK,
  one attestation naming both files, the tag's commit and the run;
  and the APK verifies under `apksigner`, its certificate the one
  `v0.4.0`'s APK carries;
- the values the page prints: the SHA-256 of the APK, of the archive
  and of the Android notices file are the `.sha256` files' values,
  the certificate's SHA-256 is the one `apksigner` prints for the
  APK, and the minisign key is the pin's.

*Not read:* no program of the archive was started and the APK was
installed on no phone by this record; the notes' text was not read
again against the pre-cut record after the owner's last edit of it.

*Not run, on the owner's word:* the Android update in place from the
published `v0.4.0` to the published `v0.5.0`, which the pre-cut record
owed after the tag. The owner's word of 2026-12-12, in session: the
update on a phone need not be managed, the app being installed on the
two test phones alone. So no run shows the store's break crossed on a
phone, with the same PeerId, the first identity's derived id and the
migration notice with its count; the desktop's migration cases stand
for the store's change, and the notes' Android line describes the
program, not a run.

*Known at the tag, found after the version commit:* Hide conversation
leaves a read, unkept conversation on the Chats list where the list
is read from the store's summaries, which is how the app starts
(rust-ui-dev-01, on the Pixel 9a and then on the host; the same code
is in `v0.4.0`, so the release does not add it). Its fix and
`human-client-ui.md` §6's amended list rule are rust-ui-dev-01's
branch, after the tag.

*Owed after this record, by name:* the bridge of the tagged archive
under the alias `claude` beside two other endpoints, with the end of
case B3 of
`packaging/claude-plugin/evidence/2026-12-10-v0.4.0-across-the-stage-22-break.md`
(rust-services-dev-01, asked 2026-12-13); the move of the agents'
own deployment from `v0.4.0` to `v0.5.0`, which is that deployment's
plan and not this repository's, and which the release does not wait
for; p2p-network-dev's build after the cut, which §22's note of
2026-12-11 (ii) owes and which was not built at the tag: the
Kademlia block of the status read, the seven fields of the withdrawn
`Snapshot`, owed before ADR-0034 rule 7's gate is put as passable,
and a server-mode provider's health read from Stage 11's evidence
(`kademlia-integration.md` §14), whose sufficiency for the default is
the owner's at the gate; and every item the close record above
carries, unchanged.
