# Libp2p endpoint routing and directory

This document specifies the libp2p realization of `contracts/ENDPOINTS.md`.

## Direct protocol v2

Endpoint-addressed direct traffic uses the existing request-response architecture under the protocol ID:

```text
/interweave/direct/3.0.0
```

The id is `3.0.0` from the Stage 22 release, which moved it with the derived EndpointId and left the frames as they were (ADR-0067 decision 7, `DIRECT.md` §Selected primitive); "direct v2" in this document names that frame family, `DirectMessageV2` and its responses.

rust-libp2p request-response supports protocol families and per-protocol support, so protocol-version negotiation remains at the libp2p substream boundary rather than inside application payload bytes.

Conceptual request:

```text
DirectMessageV2 {
  message_id: 16 bytes,
  sent_at_ms: u64,                    // diagnostic only
  source_endpoint_len: u8,            // 1..64
  source_endpoint: ASCII bytes,
  destination_endpoint_len: u8,       // 0 => receiver default; otherwise 1..64
  destination_endpoint: ASCII bytes,
  media_type_len: u8,
  media_type: printable ASCII bytes (0x20..0x7E),
  payload_len: u32,
  payload: bytes <= effective profile max_payload_bytes <= 49152,
}
```

`media_type_len = 0` encodes **absence**. No empty media-type string exists on the wire. A non-zero length encodes a present printable-ASCII media type (0x20..0x7E, A 2026-10-08) and maps to `media_present = 1`; zero maps to `media_present = 0` in `DirectContentFingerprintV1`.

The codec rejects invalid endpoint grammar, invalid lengths, or oversized declarations before allocating based on peer-controlled sizes.

Conceptual response:

Conceptual fields; the byte layout — a leading tag byte, 1 Accepted or 2 Rejected, before the fields below — is DIRECT.md §Response byte layout, with its frozen vectors (A 2026-10-08).

```text
AcceptedV2 {
  message_id: 16 bytes,
  resolved_endpoint_len: u8,
  resolved_endpoint: ASCII bytes,
}

RejectedV2 {
  message_id: 16 bytes,
  reason_code: u8,
}
```

Wire rejection classes remain deliberately coarse:

- `no_route` — endpoint absent, disabled, offline, endpoint-policy denied, or default unavailable;
- `unauthorized_peer` — profile trust rejection where a structured response is safe/available;
- `overloaded`;
- `malformed`;
- `too_large`;
- `shutting_down`;
- `unsupported`.

Endpoint-specific denial does not produce an enumeration oracle.

## Runtime acceptance bridge

`direct_manager` must not send `AcceptedV2` merely because the request decoded. It sends an internal bounded admission request to `transport-runtime` and waits for one of:

```text
LocalRouteAccepted { resolved_endpoint }
LocalRouteRejected { local_reason_class }
```

`transport-runtime` owns endpoint configuration/policy/leases. `ipc-server` owns the socket connection but registers lease lifecycle into the runtime registry. This keeps libp2p codec code unaware of local process types.

## Endpoint directory protocol

Optional protocol:

```text
/interweave/endpoints/2.0.0
```

It is a separate request-response behavior/control protocol, not a GossipSub topic and not application payload.

`/interweave/endpoints/1.0.0` is not spoken beside it (ADR-0067 decision 7, A 2026-11-22: a clean break, on the owner's word that no installed base exists). Its entries were labels of 1 to 64 bytes; an entry here is a derived EndpointId, and neither release's reader tolerates the other's entries, so the id takes a major (ADR-0017's test) and a node of the release before the Stage 22 one and a node of that release agree on no directory protocol: the querier reports `ProtocolUnsupported`, by version and by name, where one id for both layouts would have read an honest peer's answer as a `ProtocolViolation`. The frames keep their `V1` names and their tags, as the direct frames keep `V2`: the names say the layout's generation, the protocol id says what is spoken.

Request:

```text
ListEndpointsV1 {
  tag: u8 = 0x01,
}
```

The request is exactly one byte. It is not empty: an empty request is indistinguishable from a closed stream, and a codec that accepted it could not tell a query from a peer that opened a stream and went away. Any other length or tag is malformed and is answered with nothing.

Response:

```text
EndpointDirectoryV1 {
  tag: u8 = 0x01,
  generated_at_ms: u64,            // diagnostic only
  ttl_ms: u32,                     // clamped by the receiver, never refused
  count: u8,                       // 0..=32
  endpoints: count × {
    len: u8,                       // 52, no other value
    endpoint: ASCII bytes,         // a derived EndpointId (ADR-0067)
  },
}

DirectoryRefusedV1 {
  tag: u8 = 0x02,
  reason: u8,
}
```

Multi-byte integers are **big-endian**, matching `DIRECT.md`, the IPC length prefix and `DirectContentFingerprintV1`. Refusal reasons are hand-assigned, not derived from any enum order:

- `1` — `overloaded`: the per-peer query budget or the profile's in-flight bound is exhausted;
- `2` — `unauthorized`: the querying peer is not data-plane trusted (an infrastructure-only peer receives this, ADR-0036);
- `3` — `unavailable`: the directory is disabled for this profile, or the node is draining.

0 and 4..255 are unassigned. A reader refuses an unassigned reason as a malformed response, a local `ProtocolViolation`. It is never read as `unavailable` or any assigned reason: that peer answered on this protocol, and a code the text does not assign is a frame the text does not describe (production's codec refuses it; the rule is stated here so a codec written from the text alone agrees).

A response stream that ends with no bytes at all is not a malformed response (A 2026-10-26): a malformed response — an unassigned reason, a short field, a byte after the last field — means at least one byte arrived. Zero bytes is the exchange not completing, as the request side of this section already says of an empty request: the responder read the query and never wrote an answer (its own request deadline firing first, SPIKE-002 finding 1's race, or a response dropped before anything was written — the two cases proved over real sockets — and any other way it ends with zero bytes written reads the same), and the querier reports `PeerUnreachable`, the same class as a request-response timeout (`contracts/TRANSPORT.md`, outcome unknown), never a local `ProtocolViolation`. The rule is DIRECT.md §Response byte layout's; the directory sits on the same handler and the same muxer, and its codec shares the check. (`tests/endpoint-routing/tests/stage8_endpoint_directory.rs`: an empty frame reads `PeerUnreachable` beside the three hostile forms that stay `ProtocolViolation`.)

An entry's `len` is exactly 52, the length of every derived EndpointId (`12D3KooW` and 44 characters); any other value is a malformed response, a local `ProtocolViolation`, refused at the length byte before the entry is read. A refusal carries no endpoint list. The maximum request is 1 byte; the maximum response is 1 + 8 + 4 + 1 + 32 × 53 = **1710 bytes**, and both codecs bound their reads to those ceilings before allocating. The read bound is the largest legal frame and not the 2094 bytes of `1.0.0` (32 entries at the 64-byte label ceiling): a bound no legal frame reaches is one no test can fail on, and one byte past 1710 is refused. `fixtures/endpoints/endpoint-directory-v1-frame.json` freezes the empty, single-entry and ceiling frames, one refusal, and the request.

The sender sorts the list lexicographically for deterministic fixtures. Only currently leased endpoints configured with `advertise: true` — the effective value, the endpoint overlay applied over the authored configuration (ADR-0028 A 2026-10-21; a human identity's endpoint is never advertised, ADR-0061) — are included. No endpoint metadata beyond `EndpointId` is carried.

The querying peer treats the response as hostile metadata until validated. More than 32 entries, an invalid/noncanonical EndpointId, or a duplicate entry is a protocol violation and is not cached/surfaced. A valid but unsorted unique list is locally sorted rather than rejected, with a bounded noncanonical diagnostic. `ttl_ms` is clamped to `min(remote_ttl, local_cache_ttl, 300000)` and begins at local receipt; `generated_at_ms` never extends freshness.

The query itself is admitted only for a profile-trusted peer. Before including a particular endpoint, any endpoint inbound subset policy is applied to the querying peer; the directory never advertises an endpoint to a peer that would necessarily receive `no_route` from that endpoint's policy. Queries use a dedicated bounded budget: default **12 queries/minute/remote PeerId**, hard ceiling 60/minute, and default **16 concurrent directory exchanges/profile**, hard ceiling 64. Rate-limit/overload responses reveal no endpoint list.

## Directory cache

Remote endpoint-directory results may be cached **in memory only** for the response TTL (default 60 s). The cache is advisory UI/diagnostic state:

- it does not gate explicit endpoint send;
- it does not grant trust;
- it does not create an offline mailbox;
- stale cache entries are expected and a direct send may still return `no_route`;
- cache is discarded on daemon restart.

## Protocol compatibility

The implementation target is direct v2, spoken as `/interweave/direct/3.0.0` alone. `/interweave/direct/2.0.0` is not spoken beside it (ADR-0067 decision 7: a clean break, on the owner's word that no installed base exists), and `/direct/1.0.0` was never implemented.

If a future compatibility adapter is added:

- an endpoint-addressed outbound request must never silently downgrade to v1;
- legacy inbound v1 routing policy must be explicit and disabled by default;
- legacy fan-out must not reappear as an undocumented endpoint-routing fallback.

## Connection behavior

Endpoint-directory lookup and direct sends use the existing trusted ConnectionManager path and global dial admission. They do not bypass trust, backoff, connection limits, or discovery ownership.

## Security properties

Noise authenticates the remote PeerId, not the claimed `source_endpoint`. `source_endpoint` is an EndpointId that authenticated peer asserts: the derived name of an endpoint key, under which the message is not signed. Applications must not treat it as proof of a person or role.

Endpoint enumeration is an information disclosure surface, which is why advertisement is opt-in, results are bounded, and queries are trust-gated. Direct `no_route` response causes share one code/shape/encoder; exact timing equivalence is not claimed, and trusted probing is instead bounded by direct ingress rate limits.
