# Human client architecture — Model B

Status: architecture/design only. No human client implementation is included.

## Goal

Support first-party desktop and Android human clients while preserving Model B endpoint-addressing semantics. Desktop may share one profile PeerId with Claude/other local apps. Android uses its own device profile/PeerId and embeds the same transport runtime.

```text
                            remote network
                                 |
                                 v
                         PeerId / Noise identity
                                 |
                    +------------+-------------+
                    | profile transport daemon |
                    +----+---------------+-----+
                         |               |
                  EndpointRegistry   libp2p runtime
                    /          \
                   v            v
         endpoint=human      endpoint=claude
           IPC lease            IPC lease
              |                    |
       Human client UI       Claude bridge
```

`human` and `claude`, here and below, are the local aliases under which a profile names its own endpoints; where another peer's UI shows them, in the directory and trust examples, they are that UI's own labels for the ids it was given. Since ADR-0067 an EndpointId is the derived name of the endpoint's own key, and that id, not the alias, is what `source_endpoint`, `destination_endpoint`, and the directory carry; a client's `--endpoint` and `default_direct_endpoint` take either (`contracts/ENDPOINTS.md`).

On desktop the daemon owns the key/runtime. On Android the foreground-service-owned embedded `TransportRuntime` owns them. In both cases the human UI/domain layer does not own libp2p policy directly.

## Human-client process boundary

A human client has two conceptual authority surfaces, with platform-specific bindings:

### Data-plane session

Desktop uses the ordinary local IPC data socket, at IPC major version 3 since ADR-0067 (`contracts/LOCAL-IPC.md`); Android uses the equivalent in-process `LocalDataSession`:

- claims configured endpoint `human`;
- receives direct messages addressed to `human` or to a default route that resolves to `human`;
- joins/leaves broadcast channels;
- broadcasts;
- sends to `{peer, endpoint?}`;
- queries trusted-peer advertised endpoints;
- reads identity/status/peers;
- receives bounded transport events.

### Administrative/settings session

Trust changes, endpoint configuration, key rotation, daemon shutdown, bootstrap/discovery edits, and similarly sensitive actions use the separate administrative IPC socket or an offline `transportctl`-equivalent identity operation. The human data-plane socket connection can never be upgraded to admin authority by changing `client.kind`.

A network message displayed in the human client must never automatically exercise administrative operations. UI actions that mutate trust/configuration require an explicit local user gesture and the platform admin binding (desktop admin socket; Android `LocalAdminPort`).

On desktop, one executable may host both surfaces but uses separate socket authority domains/connections and therefore consumes two IPC slots while both are open. Android uses separate in-process authority objects and no IPC slot accounting.

Identity recovery is intentionally **not** part of the administrative session: recovery words are private-key-equivalent and remain in the offline `transportctl identity backup/restore` path defined by ADR-0033.

## Human application model

Human-facing concepts live above transport:

```text
Contact {
  contact_id,          // application-local
  display_name,
  peer_id,
  endpoint_id,
  avatar?,
  verification?,
}

Conversation {
  peer_id,
  endpoint_id,
  local retention state,
  unread/read UI state,
}
```

The human client persists message content only under ADR-0044: pending outbound, unread inbound, and inbound messages explicitly kept by the receiver after reading. Transport-terminal outbound and read-unkept inbound are RAM-only current-session content. This database is application state and must not be confused with transport durability: peers sending while endpoint `human` is offline receive `no_route`; the daemon provides no offline mailbox.

## Direct conversation flow

Alice runs one PeerId with `human` and `claude` endpoints. Bob's human UI targets Alice's `human` endpoint (superseded in one respect by ADR-0061 decision 5, A 2026-10-21: a human identity's endpoint is not advertised, so Bob learns the EndpointId from Alice, not from the directory, and the directory examples below predate that rule):

```text
Bob Human UI
  |
  | send(peer=Alice, endpoint=<EndpointId of Alice's human endpoint>, payload)
  v
Bob daemon
  |
  | DirectMessageV2
  | source_endpoint=<EndpointId of Bob's human endpoint>
  | destination_endpoint=<EndpointId of Alice's human endpoint>
  v
Alice daemon
  |
  | exact route
  v
Alice Human UI
```

Alice's Claude bridge does not receive that message.

If Bob instead targets the EndpointId of Alice's `claude` endpoint, only that endpoint, while active, receives it.

## Peer-only direct flow

A caller may omit the remote endpoint:

```text
send(peer=Alice, endpoint=None, payload)
```

Alice's daemon resolves exactly one configured `default_direct_endpoint`. There is never implicit all-client fan-out.

For a human-primary profile it is reasonable to configure:

```text
default_direct_endpoint: human
```

This is operator configuration, not a global convention.

## Reply flow

For an inbound direct event at Alice `human`:

```text
source_peer = Bob
source_endpoint = <EndpointId of Bob's human endpoint>
destination_endpoint = <EndpointId of Alice's human endpoint>
```

The local reply route becomes:

```text
source = Alice / <EndpointId of Alice's human endpoint>
destination = Bob / <EndpointId of Bob's human endpoint>
```

If Alice's `human` IPC lease disappears, a stale local reply route fails; it never switches to `claude` or the profile default.

## Endpoint directory UX

The human UI can ask the daemon for a trusted peer's currently advertised endpoints:

```text
Peer Alice
  available routes:
    <EndpointId>   (shown under this UI's label "human")
    <EndpointId>   (shown under this UI's label "claude")
```

The transport returns only EndpointIds. The UI may map them to locally configured labels/icons, but those labels are application-owned.

Directory absence or stale data is normal. The user may enter an EndpointId manually; explicit send does not require directory discovery.

## Trust UX

Trust is per endpoint and distinct from endpoint routing (ADR-0067 decision 6, `contracts/ENDPOINTS.md`). A peer may connect when the node's admission set holds it, the union the transport derives from the operator's list and every endpoint's own set, and each endpoint's effective set decides at its route.

A human UI may show:

```text
PeerId: 12D3...
Trusted: yes
Routes currently advertised: 1 (this UI's label: claude)
```

It must not render `claude` as cryptographic evidence that the remote process is Claude, nor `human` as proof that a particular person is present.

An authored `static_subset` narrows the operator's list for its endpoint and admits nothing beyond it; an identity's own set, kept in the endpoint overlay, is an admission source of its own. An endpoint that does not trust a connected peer refuses its route with the coarse `no_route` rejection.

## Broadcast UX

Broadcast remains ChannelId-based. EndpointId is not placed into GossipSub envelopes merely because multiple local applications exist.

Each local IPC client owns its own join references. If human and Claude both join `project-alpha`, both receive broadcast events because both explicitly joined, not because they share a PeerId.

If only the human endpoint joins, Claude receives nothing. `channels.desired` can keep the network mesh warm but still does not imply local delivery or buffering.

## Attachments and richer chat

The generic transport continues to carry opaque payload bytes with optional `media_type`. A human client may define a separate application protocol, for example a versioned JSON/CBOR chat envelope for text, attachments, read markers, reactions, or contact cards. For first-party interoperability, `application-envelope-guidance.md` recommends a minimal unauthenticated `from_endpoint` broadcast hint, but it remains application data and must never be treated as transport-authenticated authorship.

That application protocol must remain above this project. In particular, this transport does not define:

- human display names;
- read receipts;
- typing state;
- attachment storage;
- message edit semantics;
- social graphs;
- group membership;
- application E2EE.

## Local endpoint lifecycle

1. profile daemon starts and loads endpoint configuration;
2. human UI connects to the local IPC and claims its endpoint by EndpointId in `ipc/hello`, having resolved the alias `human` from the profile's configuration;
3. daemon validates configured/enabled endpoint and grants exclusive lease;
4. `human` becomes locally routable and, if configured, remotely advertised;
5. UI disconnect/restart removes lease immediately; EndpointId leases require negotiated IPC keepalive by default, so a half-open/wedged first-party client is closed and its lease released after bounded missed probes;
6. where the endpoint was advertised, the remote directory stops listing its EndpointId after fresh query/cache expiry;
7. direct requests during downtime receive `no_route`;
8. reconnect obtains a new lease and routing resumes without changing PeerId.

## Multiple windows/processes

Endpoint ownership is exclusive. Multiple UI windows should normally share one local application process/service that owns endpoint `human` rather than each opening a transport lease.

If truly independent human clients are required, configure distinct endpoints (`human`, `human.secondary`) or revisit the exclusive-lease decision explicitly. The daemon does not silently duplicate direct events across them.

## Security considerations

### Endpoint squatting

Configured-only registration plus an exclusive lease prevents accidental arbitrary route creation. Same-user malware remains capable of attacking same-user IPC and is a residual local threat.

### Endpoint spoofing over the network

A remote `source_endpoint` is authenticated only as data sent by the authenticated PeerId. It is not a sub-key or role certificate.

### Endpoint enumeration

Remote listing is opt-in (`advertise: true`), trusted-peer-only, bounded, and returns no descriptive metadata.

### Confused deputy

Network content never triggers trust changes, endpoint configuration, identity rotation, or daemon shutdown automatically. Admin operations exist only on the separate admin IPC socket.

### Default-route confusion

The default endpoint is explicit profile configuration. It is never inferred from client connection order and never changes because another endpoint happens to be online.

## Suggested initial profile

```yaml
endpoints:
  default_direct_endpoint: human
  directory:
    enabled: true
  entries:
    - key: <EndpointId of the human endpoint>.key
      alias: human
      enabled: true
      advertise: false
      allowed_client_kinds: [human-client]
      inbound: inherit_profile_trust
      outbound: inherit_profile_trust
    - key: <EndpointId of the claude endpoint>.key
      alias: claude
      enabled: true
      advertise: true
      allowed_client_kinds: [claude-channel]
      inbound: inherit_profile_trust
      outbound: inherit_profile_trust
```

Each entry names its endpoint's key file, which `transportctl endpoint init` mints, and the EndpointId is derived from that file at load or, with the file absent or unreadable, taken from the name, the entry loading in the key-missing state; an entry written by `id` is refused (ADR-0067, `contracts/ENDPOINTS.md`). `config/examples/human-desktop.yaml` is this profile in full, and the human entry is not advertised (ADR-0061 decision 5).

`allowed_client_kinds` is for configuration hygiene, not strong local authentication.

## Human-client acceptance criteria

- human and Claude share one PeerId without duplicate direct delivery;
- remote can explicitly address either endpoint;
- peer-only direct traffic resolves the configured default only;
- endpoint directory shows only active advertised routes;
- human endpoint restart does not rotate PeerId;
- offline endpoint creates no daemon-side backlog;
- human app can persist local retention state without changing transport delivery claims;
- admin actions require the platform admin binding (desktop admin socket; Android `LocalAdminPort`) and explicit local action;
- broadcast delivery still follows each client's join state;
- endpoint names never become asserted person/application identities in transport diagnostics or UI security indicators.
