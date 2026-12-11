# Transport contract

Status: **architecture contract, v2 draft**. This contract is intentionally independent of Claude Code and libp2p.

Transport v2 incorporates network-addressable local endpoints from ADR-0030. The profile still owns one cryptographic transport identity; endpoints are routes inside that identity.

## Data types

```text
TransportIdentity = opaque stable string
PeerAddressHint   = opaque backend-neutral diagnostics only (not required by consumers)
EndpointId        = derived key name, 52 ASCII characters (see EndpointId below)
EndpointAddress   = (TransportIdentity, EndpointId)
ChannelId         = ASCII identifier, 1..128 bytes
MessageId         = opaque exactly-128-bit identifier, printable form
Payload           = bytes + optional media_type
DirectDestination = { peer: TransportIdentity, endpoint: EndpointId? }
```

### EndpointId

Canonical grammar:

```regex
^12D3KooW[1-9A-HJ-NP-Za-km-z]{44}$
```

An EndpointId is the derived name of an endpoint's Ed25519 public key, written as the node's PeerId is: 52 characters of canonical base58btc, case-sensitive and compared byte for byte (ADR-0067 decision 2). It names a key, not a person, an application or a role; received from the network it is peer-asserted routing metadata. The grammar it replaced is the local alias's alone. Full semantics are in `contracts/ENDPOINTS.md`.

### ChannelId

Canonical grammar:

```regex
^[A-Za-z0-9][A-Za-z0-9._:/-]{0,127}$
```

Channel IDs are case-sensitive. No Unicode normalization is needed because v1/v2 are ASCII-only. The backend may hide raw names on the wire through a deterministic, domain-separated hash. A ChannelId has no application-defined semantics in this transport.

### MessageId

A v2 `MessageId` remains exactly **128 bits**. Increasing the identifier width is a transport/wire version change.

The canonical printable form at every **JSON boundary** — local IPC, Channel events, and the schemas under `contracts/schemas/` — is **32 lowercase hexadecimal characters**. Backends may still choose a different printable representation at a non-JSON API boundary, but the normalized value must round-trip without ambiguity, and "unambiguous round-trip" is not achievable across independent implementations if each picks its own form for the same boundary. Pinning the JSON form is what makes the identifier comparable between a Rust daemon, an Android binding, and a third-party client reading the same event.

### Payload

- bytes are opaque to the transport;
- `media_type` is advisory; when present it is **1..128 printable ASCII bytes (0x20..0x7E — the bound the schemas pin and the decoders enforce, A 2026-10-08)**; an empty string is non-canonical and rejected as `InvalidArgument` (use absence instead);
- hard ceiling for application payload bytes: **49,152 bytes (48 KiB)** for broadcast and direct operations;
- each active profile may configure a lower effective `max_payload_bytes`, never a higher one;
- the payload contract does not require UTF-8.

The Claude bridge may encode non-UTF-8 payloads for Channel `content`; that is a bridge representation concern, not a transport mutation.

## Capabilities

```text
TransportCapabilities {
  broadcast: true
  direct_delivery: true
  direct_endpoint_addressing: true
  endpoint_directory: true | false
  internet_reachability: true
  relayed_connectivity: true
  direct_path_upgrade: true
  durable_delivery: false
  offline_mailbox: false
  max_payload_bytes: <effective configured profile limit, <= 49152>
  max_channel_id_bytes: 128
  max_endpoint_id_bytes: 64
}
```

Consumers must branch on capabilities rather than infer backend behavior. `max_payload_bytes` reports the **effective configured limit for the active profile**, not merely the implementation ceiling.

## Lifecycle commands

### start(profile)

Starts or attaches to the configured transport runtime. Idempotent only when the same profile/configuration is already active. Failure categories: configuration, identity, local resource conflict, backend unavailable.

### shutdown(grace)

Stops accepting new work, drains in-flight control responses within a bounded grace interval, then terminates. It does not promise network delivery of queued messages. Inbound direct is refused from the stop's start, and a message already admitted to an open session's queue is handed to that session before it is closed, inside the grace (A 2026-11-17; `transport/libp2p/DIRECT.md` §Graceful shutdown). The rule binds both bindings. It is built for both: for the daemon first, and for the embedded binding since the change that followed, whose owner stops in three steps (`EmbeddedHost::drain`, each in-process session's last read and close, then `EmbeddedHost::stop`); `DIRECT.md` names the tests.

`shutdown` is an administrative transport operation. A concrete IPC binding must not expose it to ordinary Channel clients; see `contracts/LOCAL-IPC.md`.

### local_identity()

Returns the stable transport identity for the active profile and an explicit `identity_epoch` that increments on deliberate rotation. It does not return a private key.

### health()

Returns aggregate health plus component summaries: `healthy | degraded | unavailable`. Health is operational, not an application workflow state.

### connectivity()

Returns a backend-neutral operational summary:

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

This exposes reachability state without exposing AutoNAT server identities, relay PeerIds, raw addresses, or backend protocol internals to ordinary consumers. Detailed infrastructure diagnostics remain local-admin data. Reachability state never grants trust.

## Local endpoint context

Direct-capable local clients operate under an exclusive configured EndpointId lease established by the platform's `LOCAL-CLIENT` binding. Desktop obtains it through the IPC; Android embedded mode obtains it through the in-process local-session adapter. The generic command dispatcher receives that EndpointId as trusted local session context; callers do not provide an arbitrary `source_endpoint` argument.

A client without an endpoint lease may use diagnostics and broadcast operations if otherwise authorized, but direct `send` fails `EndpointNotRegistered`.

### local_endpoint()

Returns the caller's leased EndpointId and opaque 128-bit local lease epoch, or `none` for a non-direct diagnostics/admin client. A new epoch is generated for every granted lease, including after daemon restart; it is a stale-route discriminator, not an authorization secret or network identity.

### peer_endpoints(peer)

If the backend/profile advertises endpoint-directory capability, query a trusted peer for currently advertised endpoint routes. Results are advisory, bounded, and may be stale. A prior directory query is never required for explicit endpoint send.

Failure categories include `UnauthorizedPeer`, `PeerUnknown`, `PeerUnreachable`, `ProtocolUnsupported`, `Timeout`, and `Overloaded`.

## Subscription commands

### join(channel)

Acquire a local subscription reference to `channel` for the calling local client. Multiple local endpoints/clients may independently join. The daemon keeps the backend subscription while at least one local reference exists or while persistent configuration requires it.

Success means local subscription state was accepted; it does not prove remote peers exist.

### leave(channel)

Release the caller's subscription reference. Idempotent if the caller has no reference. It does not force other local clients to leave.

### subscriptions()

Returns the caller-visible channel set and aggregate local reference state without exposing backend mesh peers. The caller-visible set is distinct from profile-level `channels.desired`, which can keep backend subscriptions warm without granting any IPC client a join reference.

### Profile-desired subscriptions

`channels.desired` is a daemon/profile configuration mechanism, not an implicit local-client join. A desired channel may keep the backend GossipSub subscription/mesh warm while zero IPC clients are attached or joined. Inbound messages for such a channel are still validated and may participate in normal GossipSub propagation, but with no interested local IPC client they are dropped at local dispatch: **no buffering, replay, or future delivery is created**.

## Messaging commands

### broadcast(channel, payload, options?)

Publishes to all reachable trusted peers participating in the mapped broadcast topic.

The calling local client **must currently hold a join reference for `channel`**. v2 does not implicitly join, publish-and-subscribe, or borrow another local client's subscription. If the caller is not joined, return `ChannelNotJoined` before backend publication.

EndpointId is not inserted into the GossipSub envelope by the transport. Broadcast remains peer/channel scoped.

Success means the local backend accepted the publish. It does **not** guarantee any remote reception. Failure categories include invalid channel, `ChannelNotJoined`, oversized payload, overload, backend unavailable, and publish rejected.

### send(destination, payload, options?)

Sends one direct transport message using the backend's dedicated one-to-one protocol.

`destination` is:

```text
{ peer, endpoint? }
```

where omitted endpoint asks the receiver to route to its explicitly configured `default_direct_endpoint`. Omission never means local fan-out.

Default semantics:

- caller must own an active EndpointId lease; otherwise `EndpointNotRegistered`;
- source endpoint is derived from that lease and cannot be caller-spoofed;
- malformed/noncanonical explicit EndpointId input returns `InvalidArgument` before network work;
- endpoint outbound policy may narrow profile trust; a destination excluded by it returns `UnauthorizedPeer` locally before dialing;
- active `PeerTrustPolicy` applies to outbound remote direct destinations;
- `send({peer: local_identity(), ...}, ...)` returns `InvalidArgument`; self-dial is never attempted;
- an untrusted destination returns `UnauthorizedPeer` locally **before dialing**;
- connection reuse is allowed;
- for an authorized peer, runtime may dial using already-known direct or relay reachability paths; path selection is transparent to EndpointId/direct semantics. A `send` to an authorized peer that is not connected and has a known path dials once, within the command deadline; a peer the dial gate holds — its backoff running with no untried address (ADR-0011 §Address-scoped failure, A 2026-10-01), every known path quarantined, or its only known paths circuit routes held at their relay hop (A 2026-10-21) — is `PeerUnreachable` at once, the bare code the taxonomy has (its split stays carried, plan §17), what held it readable in the peer's admin diagnostics row (`backoff_until`, `quarantined_until` or `route_held_until`, `last_outcome` `denied`; `CONNECTIVITY.md` §19) and in the connectivity line, never in the error (A 2026-10-06; before it the runtime never dialled on a send, `NotConnected` answering `PeerUnreachable` immediately — `CONNECTIVITY.md` §12). A send held for its dial is still a `send`: wherever the runtime answers it by policy rather than by the network — on the wire when the connection is retained, or refused when that connection is refused at retention — it re-asks the lease, the trust and the reachability checks in this list's order — the lease first (`EndpointNotRegistered` when the lease ended while the send waited; an endpoint narrowing is the list's own `UnauthorizedPeer`), the drain next (`ShuttingDown`), then trust with the endpoint's outbound narrowing (`UnauthorizedPeer`), and only then reachability (`PeerUnreachable`); what was fixed at arrival — argument shape, self-send, payload size — is not re-asked; a network outcome — the dial failed with nothing else on its way, the horizon reached, the caller gone — answers `PeerUnreachable` without re-asking, since the caller's next `send` is admitted through the same list; a stop answers every held send `ShuttingDown` (A 2026-10-07, on #212's open question from #208; the refusal-at-retention exit asked trust alone before this text);
- command deadline default: 10 s, configurable 1..60 s;
- success requires a remote **transport-accepted** response and returns the endpoint that actually accepted the message;
- a retry using the same message ID and destination selector is deduplicated against the first accepted route; a later default-endpoint change must not reroute that retry;
- no automatic application retry;
- no ordering guarantee across concurrent sends;
- no offline queue.

For an authorized target:

- `PeerUnknown`: no usable candidate reachability information is known for the target;
- `PeerUnreachable`: candidate information exists, but connection/protocol negotiation fails or misses deadline;
- `RemoteEndpointUnavailable`: remote direct v2 responds with coarse `no_route`; the local API does not claim whether the endpoint was unknown, offline, disabled, policy-denied, or default-unavailable.

Reachability information the profile configures is known from the moment the runtime serves a session: what an enabled static-bootstrap provider (its authored entries and the bootstrap-peers overlay's alike) and an enabled peer-cache provider emit as their initial state (`discovery/COMPOSITION.md` §Phasing) is in place before the first `send` can be asked, so a direct send to such a peer is not answered `PeerUnknown` because the first discovery round has not yet run. `PeerUnknown` is a not-dispatched category (§Error model) a client reads as nothing to wait for, so it is not the answer to a race with the runtime's own start; `PeerUnreachable` is not put in its place and no category is added. What only a running provider learns — mDNS, Kademlia — is unchanged: a peer known through those alone is `PeerUnknown` until one of them has reported it. A private-range address is among it on a wildcard listener (`0.0.0.0`, `::`) too, although the address boundary admits one only beside a private listener of its family (ADR-0052 rule 3): the substrate answers a wildcard listen after its listener has reported the addresses its interface watcher holds, so the host's private listener is counted before the providers' initial state is offered (`transport/libp2p/DIRECT.md` §Peer not connected; as this was found, the listen answered at its first, loopback, address and a cached LAN peer was answered `PeerUnknown` in about one start in six). An interface the watcher has not seen by then — on Android, where `getifaddrs` answers nothing until the platform's view arrives, and on a host whose address dump reaches the watcher in more than one read (hundreds of addresses), whose later part may come after the answer — is not waited for: a candidate refused for want of it is offered again at the first discovery round after the boundary widens. (Ruled 2026-11-26: as this gap was found, a send arriving between start and the first discovery round was answered `PeerUnknown` for a configured peer.)

A direct send never commands discovery providers to perform an ad hoc global search.

### peers()

Returns normalized peer diagnostics: identity, trust state, connection state, preferred path class (`direct | relayed | none`), last-observed time, and high-level discovery provenance names. Multiaddresses and relay infrastructure identities are omitted from the Claude default view but may be available to a local diagnostics CLI.

## Events

```text
PeerConnected { peer, path: direct | relayed, observed_at }
PeerPathChanged { peer, previous: direct | relayed, current: direct | relayed, reason_class, observed_at }   -- the runtime's event always carries previous; the SESSION projection (LOCAL-CLIENT.md section 2, ipc/path-changed 1.1.0) omits it when the route begins (reason_class route_established) or a routed peer connects again (reconnected), a route being a session notion, A 2026-10-09
PeerDisconnected { peer, reason_class, observed_at }
ConnectivityChanged { summary: ConnectivitySummary }
MessageReceived {
  message_id,
  mode: broadcast | direct,
  source_peer,
  source_endpoint?,        // required for direct, absent for broadcast
  destination_endpoint?,   // resolved local endpoint for direct, absent for broadcast
  channel?,
  payload,
  received_at,
}
SubscriptionChanged { channel, state }
EndpointLeaseChanged { endpoint, state: registered | released | revoked, lease_epoch, at }
TrustPolicyChanged { revision, at }
TransportDegraded { component, reason_class, since }
TransportRecovered { component, at }
OverloadObserved { boundary, dropped_count_delta }
IdentityChanged { previous, current, identity_epoch }
```

`PeerConnected` represents logical peer availability, not every underlying libp2p connection. A DCUtR-created direct connection for an already-usable relayed peer is surfaced as `PeerPathChanged`, after the stability gate, rather than a false reconnect.

A direct `MessageReceived` event is emitted only after transport authentication, profile trust admission, endpoint route/policy admission, framing/size validation, deduplication, and successful enqueue to exactly one owning local endpoint client.

A broadcast `MessageReceived` event remains join-filtered per local client.

`TrustPolicyChanged` is operational state only. Revoking a connected peer also closes its data-plane connection and produces `PeerDisconnected { reason_class: policy, ... }` where applicable. That is the rule until the Stage 22 release, while the node holds one list; from that release the close and the event come when the peer leaves the admission set, by whichever write removed it from the last set that held it, and a revoke that leaves it in another set closes nothing (ADR-0067 decision 6, A 2026-11-19).

## Error model

Stable categories, with backend detail hidden in diagnostics:

- `InvalidArgument`
- `PayloadTooLarge`
- `ChannelNotJoined`
- `EndpointNotRegistered`
- `EndpointUnknown`
- `EndpointInUse`
- `EndpointDisabled`
- `EndpointClientKindDenied`
- `CapabilityDenied`
- `UnauthorizedPeer`
- `PeerUnknown`
- `PeerUnreachable`
- `RemoteEndpointUnavailable`
- `Timeout`
- `CancelledBeforeDispatch` and `CancellationRaced` (one `Cancelled` until A 2026-10-02: the two are what the API type and the wire carry)
- `Overloaded`
- `BackendUnavailable`
- `ProtocolUnsupported`
- `ProtocolViolation`
- `VersionIncompatible`
- `ShuttingDown`
- `Internal`

Errors may include a non-sensitive diagnostic code and retry hint (`never | caller_may_retry | retry_after`).

**Dispatch state (A 2026-10-02).** A failed `send_direct` or `broadcast`
answers one of the categories above, and the caller must know whether
the request can have left this node before it failed: a person is told
"not sent" only when that is true. Each category is placed in the MOST
CONSERVATIVE class it can occur in — the categories are fieldless, so a
client cannot tell a local refusal from a remote one under a shared
code, and a binding that can tell them apart says so in its diagnostic,
never in the category.

- **Not dispatched** — refused before any byte left this node, so the
  remote never saw it: `InvalidArgument`, `ChannelNotJoined`,
  `EndpointNotRegistered`, `EndpointUnknown`, `EndpointInUse`,
  `EndpointDisabled`, `EndpointClientKindDenied`, `CapabilityDenied`,
  `PeerUnknown`, `VersionIncompatible`, `CancelledBeforeDispatch`. A
  client may report these as "not sent".
- **Dispatched and refused** — the remote may have received the request
  and answered that it did not accept it, or the refusal was local; a
  client reports both as "not delivered", never as "not sent":
  `RemoteEndpointUnavailable` (only ever the remote's answer),
  `Overloaded` (local admission, or the remote's queue — LOCAL-CLIENT.md
  §4), `UnauthorizedPeer`, `PayloadTooLarge` and `ProtocolUnsupported`
  (each also the remote's refusal mapped back to the local code: the
  remote's trust, size and protocol checks run on a request, or its
  prefix, that it has read; the remote's other `Overloaded` sources — its
  ingress rate limit, its dedup reservations (ADR-0019) — map the same).
- **Outcome unknown** — the request may have reached the remote and may
  have been accepted; a client reads this as "not confirmed", never as
  "not sent" or "not delivered": `Timeout`; `CancellationRaced`;
  `PeerUnreachable` (the substrate maps a request-response timeout, a
  closed connection, a transport I/O failure and a response stream that
  ended with no bytes — the remote read the request and never answered,
  which is how its own deadline firing first reaches the sender,
  SPIKE-002 finding 1 (A 2026-10-26) — to it, each of which
  can follow a written request; a dial failure or the absence of a
  current connection is reported under the same code until it is
  split); `BackendUnavailable` and `ShuttingDown` (a call pending as the
  binding or the runtime ended — and a remote `ShuttingDown` refusal
  reaches the caller as `BackendUnavailable`); `ProtocolViolation`;
  `Internal`.

Each class describes THIS attempt. After an earlier attempt under the
same identity ended with the outcome unknown, a later failure in ANY
class leaves the message "not confirmed" — a later `ChannelNotJoined` or
`CancelledBeforeDispatch` says nothing about what the first attempt
delivered — and only an acceptance confirms it.

A retry under the same dedup identity (ADR-0019: a direct retry reuses
the same message ID; broadcast dedup is keyed the same way) is safe in
every class WITHIN the receiver's dedup window — bounded and not
persistent (ADR-0019), so a retry outside it, or after the receiver
restarted, may present the message again. Splitting `PeerUnreachable`
into a pre-dispatch code and an outcome-unknown one, and the local and
remote halves of the shared codes above, are vocabulary changes on an
active contract, carried to the substrate (plan §17, "Carried by name").

## Cancellation

Every command has a request ID and cancellation token/deadline. Cancellation means the local caller no longer waits. It cannot retract a broadcast already published or a direct frame already accepted remotely. Implementations must surface this race honestly.

## Backpressure

No boundary is unbounded. Default architecture limits:

| Boundary | Default |
|---|---:|
| backend -> runtime normalized event queue | 1024 events |
| runtime -> each IPC client | 256 events |
| each client outstanding commands | 64 |
| concurrent direct sends per peer | 8 |
| concurrent direct sends total | 128 |
| configured endpoints/profile | 16 |
| advertised endpoints/profile | 16 |

When a local event queue is full, the runtime drops according to policy and increments diagnostics; it does not create a hidden durable queue. A direct inbound request whose target endpoint queue cannot accept the event is rejected as overloaded rather than acknowledged and lost.

## Delivery semantics

v2 intentionally provides:

- realtime, best-effort broadcast among locally admitted data-plane peers;
- direct transport acceptance into one resolved local endpoint queue, not application acknowledgement;
- local at-most-once presentation after bounded ephemeral deduplication;
- no global ordering;
- no durable network store;
- no offline mailbox;
- no exactly-once guarantee.

## Versioning

The **transport contract version** is a semantic major/minor pair. Endpoint addressing changes caller context, direct destination, and direct event semantics and therefore started transport contract major **v2**. The derived EndpointId (ADR-0067) changes the value every one of those carries — a caller's endpoint, a direct destination and a direct event's source are a key's name where they were a label, and a consumer written against v2 holds ids no node of the Stage 22 release accepts — and therefore starts transport contract major **v3**, `"3.0"` in `hello_response.transport_contract_version`, with that release (ADR-0067 decision 7, A 2026-11-24; ADR-0030's amendment of the same day records it). Nothing else of the contract changed with the major; where this document and those under it say "transport v2" of a rule ADR-0030 introduced, the rule stands in v3.

Backend protocol versions and IPC versions are negotiated separately. Because no production v1 plugin/daemon exists, the implementation roadmap targets v2 directly rather than requiring a legacy fan-out compatibility layer.


See [`CONNECTIVITY.md`](./CONNECTIVITY.md) for normalized Internet reachability semantics.
