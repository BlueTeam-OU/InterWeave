# Claude-facing tool surface

Names are conceptual; final packaging may namespace them to avoid collisions.

| Tool | Input | Meaning |
|---|---|---|
| `broadcast` | `channel`, `content`, optional `content_type` | publish realtime to a logical channel; caller must already be joined |
| `send` | `peer`, optional `endpoint`, `content`, optional `content_type` | direct send to a trusted PeerId and optional remote EndpointId; omitted endpoint requests remote default route |
| `reply` | `reply_token`, `content`, optional `content_type` | follow the exact route of a prior inbound event subject to current trust/subscription/endpoint-lease state |
| `join` | `channel` | acquire local subscription |
| `leave` | `channel` | release local subscription |
| `identity` | none | show local profile PeerId and this bridge's local EndpointId |
| `status` | none | high-level bridge/daemon/discovery/network health, endpoint lease, this bridge's joined channels, and in pull mode the pull queue's depth, whether the drain is paused and since when |
| `receive` | optional `max` | **pull mode only** (ADR-0023 A 2026-10-07): take what the bridge holds for this session — direct messages and broadcasts, in the order taken from the session, never waiting — one result `{events: [{kind, content, meta}], remaining, paused}`; `max` defaults to the granted `event_queue` and is clamped to it (`CHANNEL-EVENT.md` §Delivery); absent in push mode, where delivery is the Channel notification |

`content_type` is the Claude-facing name only. The bridge maps it to/from generic transport `Payload.media_type`.

## Bridge endpoint

Every direct-capable Claude bridge is configured with one local endpoint, named in `--endpoint` by its alias or by its EndpointId, and claims the id during the IPC handshake. An alias such as `claude` is a local name of the profile's configuration and never reaches the daemon or the wire (ADR-0067; `contracts/ENDPOINTS.md` §Configured endpoint set).

From the Stage 22 release (ruled 2026-11-19 for the bridge's builder): the bridge resolves an alias before it connects, through `profile-config`'s readers and so over `config.yaml` and the endpoint overlay's added entries alike. An alias that resolves to no entry, or an alias given against a configuration that does not load, is a start that cannot work, `refused` with class `endpoint_alias`; given an id, a configuration that does not load is tolerated as it was, since the id needs no lookup. The bridge holds no endpoint key and reads nothing under `endpoint-keys/`: a lease proves no possession of a key, nothing the bridge sends is signed under one in Stage 22, and whether an endpoint's key is missing is not reported to a data session (it returns with ADR-0064). The bridge's log file is named by the `--endpoint` argument as given, which exists before any configuration is read, so an endpoint started once by alias and once by id has two log files.

The bridge never accepts a `source_endpoint` tool argument. Its active IPC endpoint lease is the source of every direct send/reply.

If the configured endpoint is already leased by another process, direct operations fail clearly; the bridge must not silently choose a different route.

## What is not a Claude tool

- approve/trust/revoke peer;
- create/enable/rename/rebind local endpoints;
- mutate endpoint ACLs/advertisement/default route;
- rotate key;
- edit private configuration;
- add bootstrap infrastructure;
- dump multiaddresses/Swarm internals;
- force Kademlia queries;
- inspect private keys;
- stop/shutdown the shared transport daemon;
- execute arbitrary network protocol operations.

Those are local administrative/diagnostic actions available only on the admin socket. The Channel IPC client uses the data socket and cannot be granted `admin.endpoints` or `admin.shutdown`.

## Direct send semantics

Examples:

```text
send(peer=P, endpoint=E, content="hello")
```

targets exactly the endpoint `E` of `P`, `E` being an EndpointId in its derived form (`12D3KooW…`, ADR-0067). A label or an alias such as `"human"` is not an EndpointId: the bridge refuses the call naming the `endpoint` argument, before anything is sent, and resolves no remote alias, since an alias is a local name of one profile's configuration.

```text
send(peer=P, content="hello")
```

asks `P` to resolve its configured `default_direct_endpoint`. It does not request broadcast/fan-out.

Result wording includes the endpoint that actually accepted the message when transport v2 returns it. `RemoteEndpointUnavailable` is intentionally coarse and does not claim whether the endpoint was unknown, offline, disabled, default-missing, or endpoint-policy denied.

## Reply semantics

For direct inbound messages, `reply_token` captures:

```text
remote_peer
remote_source_endpoint
local_destination_endpoint
local_endpoint_lease_epoch
```

Reply sends from the bridge's same currently leased local endpoint to the original remote source endpoint. If the bridge lost/reacquired the endpoint and the lease epoch changed, the stale token fails rather than switching routes.

Current outbound endpoint/profile trust policy still applies. A revoked peer fails `UnauthorizedPeer` before dialing.

For broadcast inbound, reply publishes to the same channel. The bridge must still hold its join reference; otherwise `ChannelNotJoined`.

Claude can choose explicit `send(peer, endpoint?, ...)` if it wants a private response to a broadcast source, subject to trust and endpoint routing.

## Status visibility

`status` includes:

```text
local_peer_id
local_endpoint                     # the EndpointId, never the alias (Stage 22)
local_endpoint_alias               # the entry's alias, present when it has one and the configuration loaded (Stage 22)
endpoint_lease_state
endpoint_lease_epoch
joined_channels
profile_desired_channels
rejoin_refused
transport_health
pull_queue { depth, paused, paused_since, pending: [{channel, op}] }   # pull mode only (A 2026-10-07)
lease_gap { lost_epoch, epoch, since, until }   # the last lost-and-regained lease, until the next loss; absent while the lease has never been lost (A 2026-10-22)
refused { class, reason }   # a start that cannot work, endpoint_lease_state `bridge refused`, and nothing else (A 2026-10-22)
dropped_cards { photo_size, photo_encoding, photo_media_type, name, missing_field, stray_member, duplicate_member, unreadable, identity_key, signature, envelope, broadcast }   # counts since start, every reason present, zero included (A 2026-10-22)
log { level, file, file_error? }   # the bridge's own log, beside `refused` too (A 2026-10-24)
broadcast_loss { queue_overflow, ingress_refused, since } | { unavailable }   # the open session's two loss counts and when it opened, or why they could not be read (A 2026-10-25)
```

`joined_channels` and `profile_desired_channels` remain distinct. A profile-desired backend subscription does not authorize bridge broadcast or make it an inbound consumer.

Where each comes from (A 2026-10-06, Stage 16 step 3): `local_peer_id` is the session's `local_peer` (`contracts/LOCAL-CLIENT.md` §2), learned at open. `profile_desired_channels` is read from the profile's non-secret configuration document through `profile-config` (`ProfileConfig::load` over the same `ProfilePaths` that give the data socket; the socket paths themselves need no document read) and is reported **as configured**: the profile document's statement, not the daemon's live subscription state, which nothing on the data plane reports. When that load fails, `status` reports the field as unknown with the load error's class, never as an empty list. `joined_channels` are the joins the bridge made through its join tool and nothing else: the bridge joins no channel by configuration, a reconnect re-takes exactly the joins it held, and a profile-desired subscription confers no bridge membership. `rejoin_refused` lists `{channel, error}` for each re-join the daemon refused at a reconnect — `error` the join's error class, the vocabulary §Tool results uses — each row held until the next join or leave of that channel; `status` is the only place the model learns it, never a channel event and no MCP logging notification (the bridge's log records the error's class, not the channel) (`plugin/LIFECYCLE.md` step 6). `dropped_cards` (A 2026-10-22, ADR-0059 decision 7) is the bridge's own count of HumanChatV2 contact cards it dropped since start, one key per fixed reason of `contracts/CHANNEL-EVENT.md` §Content's closed set, the key names stated there; every key is present, zero included, so a missing key is a build that does not know the reason. `refused` (A 2026-10-22) is a start that cannot work, served rather than exited, since the host does not start the bridge again (`LIFECYCLE.md`): `endpoint_lease_state` is `bridge refused`, the bridge declared no `claude/channel` capability and holds no session, and every other tool answers the refusal as an error. `class` tells the causes apart: `usage` (the arguments: a missing or repeated flag, an endpoint that does not parse, a delivery mode other than `push` or `pull`, a `--log-level` other than `error`, `warn`, `info` or `debug`), `home_unset` (`$HOME` unset where an XDG default needed it), `runtime_dir_unset` (`XDG_RUNTIME_DIR` unset; there is no fallback), `profile_name` (a name that could escape or hide in a path), `paths` (any other failure resolving the profile's paths) and `endpoint_alias` (an `--endpoint` alias that no entry carries, or one given when the configuration does not load, §Bridge endpoint; its `reason` names no alias); `reason` is the text, which names the profile when the profile is the cause and carries nothing a peer sent. `lease_gap` (A 2026-10-22, CHANNEL-EVENT.md §Delivery) is set when the bridge regains its lease after a loss and names the epoch it lost, the one it holds, and the RFC3339 UTC instants of the loss and the regain; messages addressed to the bridge in that window were never received and nothing replays them; it is state and not an event, so `status` is where a model learns it, and in pull mode the first `receive` after the regain carries the same object. `log` (A 2026-10-24, architect-cto's request of that day) is the bridge's own log: `level` the one it writes at (`error`, `warn`, `info` or `debug`, from `--log-level`, `info` when absent), `file` the absolute path of its file -- `claude-channel/<endpoint>.log` under the profile's state directory, owner-only, moved to `<endpoint>.log.1` before a line would take it past 1 MiB -- or `null` when there is none, and `file_error` the class of why: `no_profile` (the arguments did not parse, so no profile and endpoint named a file), the start's own refusal class where that left no state directory to derive (`home_unset`, `profile_name`), `directory_not_private`, `unsupported_platform`, `directory`, or `write` once a write to the file has failed since the start (it stays set). Its lines are those it also writes to stderr, and carry no message content, reply token, message id, PeerId, or endpoint or channel identifier (observability.md §Principles, TM-32). `broadcast_loss` (A 2026-10-25) is the open session's `session.losses` read at the moment of `status` (`LOCAL-IPC.md` §Push events and overload, IPC 2.11; `LOCAL-CLIENT.md` §7 item 15), the two counts under the wire's own names and `since`, the RFC 3339 UTC instant that session opened: the counts are the session's, so a reconnect starts them at zero and `since` moves, and the bridge keeps no sum across sessions, since what a session lost between its last read and its end is unreadable and a sum would hide it. The two keys promise different things and a reader keeps them apart, as the contract does: `queue_overflow` is a lower bound on broadcasts LOST to this session — admitted, their dedup entry recorded, so a republish within the dedup window is a duplicate; `ingress_refused` counts copies the ingress gate refused on the session's channels, a signal that broadcasts were refused there, not a count of distinct losses, since a republish of a refused id may still arrive. Neither counts what the mesh dropped before admission, so zero means none counted, never none lost. When the counts cannot be read the member is `{ unavailable: <class> }`, never zeros: `no_session` (the daemon away, or the endpoint refused), `protocol_unsupported` (a connection without `session.losses`, the IPC client's own answer; none on major 3), `pull_queue_full` (pull mode paused: the read would wait behind events the bridge is not taking, so it is not sent, as `send` and `join` are refused then), or the error's class otherwise. The read drains events while it waits, as every other call of the bridge does.

## Tool results

Wording must be exact:

- receive (pull mode): events in the order taken from the session; `paused: true` means the bridge has stopped draining because its queue is full (the liveness clock starts only once the IPC client's own buffer fills behind it) — never "the daemon is refusing" (it refuses only once its own queue is full) and never "messages were lost here" (the bridge drops nothing it took; what a wedge close loses is the daemon's, `CHANNEL-EVENT.md` §Delivery); an empty queue returns `events: []` at once — the tool never waits; Under the shipped keepalive that clock runs 70 s to 100 s (`CHANNEL-EVENT.md` §Delivery gives the formula), so a host that polls less often than once a minute while paused can lose what the daemon held; a host that leaves `receive` uncalled past it loses the direct messages the pipeline held, their senders holding `AcceptedV2` (CHANNEL-EVENT.md §Delivery, the figures of 2026-10-22).
- pull queue full (pull mode): `send`, `reply`, `broadcast`, `join` and `leave` answer at once with the bridge-local error "the pull queue is full: call receive first" — never `Overloaded`, never a stall; a call in flight when the queue fills is cancelled and answered the same, with "cancelled in flight, outcome unknown" — the cancel is advisory, so a repeated `send` or `broadcast` may go twice and is never re-issued; a cancelled `join`, re-join or `leave` is re-issued by the bridge once the pause lifts and listed in `status.pull_queue.pending` until its answer lands;

- broadcast: "accepted for local publish" — never "delivered to all peers";
- direct: "remote transport accepted at endpoint <id>" — never "remote human/Claude processed";
- remote route failure: `RemoteEndpointUnavailable` without endpoint-existence claims;
- unauthorized destination: explicit `UnauthorizedPeer`;
- not joined: explicit `ChannelNotJoined`;
- endpoint lease absent/conflict: explicit local endpoint error;
- overload/drop: explicit error or degraded status, not false success.


`status` includes the normalized `ConnectivitySummary` (direct-inbound classification, relay readiness/targets, relayed-path count, hole-punch activity). It does not expose raw relay/probe control operations to Claude.
