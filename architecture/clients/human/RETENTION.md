# Human-client message retention contract

Status: **Frozen first-party application contract; transport remains non-durable.**

This contract defines which HumanChatV2 message content may exist in durable first-party human-client storage on desktop and Android. It does not add a transport mailbox, daemon spool, network delivery guarantee, read receipt, or cross-device synchronization.

## 1. Core invariant

Message content is durable only in these states:

| Direction / state | Durable application content? |
|---|---:|
| outbound, not yet transport-terminal | **YES** |
| outbound, transport-terminal | **NO** |
| inbound, unread | **YES** |
| inbound, read and not explicitly kept by the receiver | **NO** |
| inbound, read and explicitly kept by the receiver | **YES** |

For direct sends, `AcceptedV2` is the transport-terminal event for retention. For broadcast sends, successful local `broadcast()` publication is the transport-terminal event because broadcast has no per-recipient acknowledgement. The UI must not call broadcast publication "delivered to recipients".

A message that is not durable may remain in bounded process memory for the current human-client session so the current conversation can render it. It is not serialized during shutdown and may disappear on crash/process death.

## 2. Outbound state machine

When the human chooses Send, the application first creates a durable pending-outbound record and only then invokes transport:

```text
compose
  |
  v
PENDING_OUTBOUND (durable)
  |
  +-- transient/ambiguous failure --> remains durable
  |
  +-- user cancels/deletes --------> delete durable record
  |
  `-- transport-terminal ----------> delete durable record
                                      |
                                      `--> optional RAM-only rendering until session ends
```

The durable pending record preserves the destination selector, HumanChatV2 `app_message_id`, the transport message id (minted once at commit, HUMAN-CHAT.md, and reused by every retry, ADR-0019), payload/media type, creation time, and retry state needed by the application (A 2026-10-16). It does not live in `TransportRuntime`, IPC, the daemon, peer cache, Kademlia, relay state, or endpoint queues.

A retry reuses the same HumanChatV2 `app_message_id` and resends the stored byte-identical payload (ADR-0050). Transport-level retry/idempotency continues to follow the frozen direct-message contract and its bounded dedup window; the human client must not claim exactly-once application delivery.

An explicit cancel the person takes back inside the client's undo window re-enters this diagram at Send for the same message: the client commits a pending record carrying the cancelled record's `app_message_id`, transport message id, destination selector, media type, stored byte-identical payload and attempt count before any attempt, so the undone send is the retry above and not a new message and after a restart `may_have_reached` is rebuilt from the carried attempt count as it would have been for the cancelled record (`attempts > 0`); the restore is offered only while the session still holds that record, and it is not a new durable state (A 2026-10-16).

Pending outbound content is **not eligible for cross-device/system backup** in standard v1. Its purpose is local crash/restart survival, not delayed delivery from another device or restored image.

## 3. Inbound state machine

A direct envelope from a trusted peer's 65th distinct source endpoint — distinct among the direct conversations the store indexes for that PeerId and the routes it keeps under contacts for it, from the Stage 22 release those of the identity the envelope reached and no other's (A 2026-11-19) (STATE.md; the check in the client's commit path, built by the start window's second batch) — is malformed under HUMAN-CHAT.md (A 2026-10-27): the client stores nothing and presents nothing, counts it under one fixed reason, and no unread row is created for it; a store read the check needs that fails is a commit failure, the inbound discarded unstored and the failure reported as any commit failure is.

After the human client consumes a valid inbound application event, it commits the message as unread before normal UI presentation/notification:

```text
inbound event consumed by human client
  |
  v
UNREAD_INBOUND (durable)
  |
  v
locally read/presented under UI read policy
  |
  +-- receiver explicitly chooses Keep --> KEPT_INBOUND (durable)
  |
  `-- no Keep --------------------------> READ_EPHEMERAL (durable copy deleted)
```

`read` is a local UI state only. It does not generate a network read receipt and does not prove the human actually perceived the content.

The receiver may mark an inbound message `Keep` **only after it has entered the local read state**. A received `contact_card` (ADR-0059, A 2026-10-21) is the one inbound item with no `Keep`: it is a proposal, unread until shown and gone at process exit if not accepted, and Accept — which writes the contact store, not a message row — is its only durable outcome; a client offers no Keep on it and refuses one asked through any other path. Remote payload fields, EndpointId names, contacts, senders, notification actions, or application envelope fields can never force durable retention.

If a read-but-unkept message is still visible in the current process, a later explicit `Keep` action may write it back as `KEPT_INBOUND`. If the process exits before that action, the content is gone by design.

If the receiver removes `Keep` from a kept message, its durable content is deleted immediately. It may remain RAM-only for the current session.

## 4. Acceptance boundary and crash honesty

Transport direct `AcceptedV2` still means only that the remote endpoint queue accepted the event. It does **not** mean the human application committed the unread record.

Therefore there is a bounded handoff window between transport endpoint-queue acceptance and first-party human-store commit. The human client must consume and persist inbound events promptly, but it must not strengthen the network delivery claim. If the process/storage fails in that window, an already transport-accepted message can still be lost.

A session that ends in order is no such failure (A 2026-11-28). When a client closes its data session, the end of its lease and the taking of its endpoint queue are one step, and what the queue held and had not pushed is then handed to the closing client, before the stream ends, under the bounds of the stop's hand-over (`contracts/LOCAL-IPC.md`; `transport/libp2p/DIRECT.md` §Graceful shutdown). The human client must commit as unread what the close hands it, whether the close returns it or, failing, carries it in its error (`contracts/LOCAL-CLIENT.md`), as it commits any other inbound event, before it treats the session as closed; the lease is free by then, the hand-over following the release (`contracts/LOCAL-IPC.md`). As the hand-over was built the human client discarded what its close returned, so the remainder reached a closer that kept none of it; the human client's close has committed it since, every close but a Remove's (`tests/human-retention/tests/close_remainder.rs`, in process and over IPC). A remainder the store cannot take degrades the client, as any other inbound it cannot take does, on a close the client makes while it goes on running, a lost session or a failed join (the facade tests of `crates/human/transport-client`); on the close that ends the client there is no state left to degrade, and what the store did not take is counted as unstored. What the window can still lose is therefore: a connection lost with no close, a store that cannot commit (the degradation below), and a client that did not read within the hand-over's bounds, whose remainder the transport drops and counts. The one orderly close that commits none of what it is handed is the close of an identity's Remove, which deletes that identity's messages on the person's confirmed choice (ADR-0061 decision 7). As the gap was found, the daemon dropped a session's queue at a client's close, so a message answered `AcceptedV2` and not yet pushed was lost on a normal close, which this section had allowed only for a failure.

If the durable human store becomes unavailable or cannot accept new unread content, the first-party client must surface storage degradation and stop presenting itself as a healthy durable human receiver. It should release/disable the human direct endpoint **and suspend its local human broadcast joins/delivery** until storage capacity is restored rather than knowingly accepting an unbounded stream it cannot retain. Profile-level `channels.desired` may keep the GossipSub mesh warm with no local human consumer, preserving the existing no-buffer rule. This application reaction does not alter transport protocol semantics.

## 5. Durable store contents

The message-content store contains only:

```text
pending_outbound
unread_inbound
kept_inbound
```

There is no permanent general conversation-history table containing delivered outbound plus every received message.

Content-free application metadata may be stored separately when needed for indexes, contact routing, migration, diagnostics, bounded duplicate suppression, or UI preferences. Such metadata must not be sufficient to reconstruct deleted message bodies. The duplicate-suppression record is STATE.md's `read_pairs` (A 2026-10-03): origin, application message id and a time, bounded, nothing of the body — so a message read and not kept stays gone across a restart even when a copy arrives again.

The rows of an added identity whose EndpointId an answered `admin.endpoints.list` lacks while its key file is at its key path stay in the store (ADR-0061 decision 7, A 2026-12-24). The client does not hold that identity meanwhile: it shows, counts and notifies nothing of those rows and attempts none of its pending outbound. They are that identity's again, as they were, once a list that answered holds its id. An identity a replaces record names, the old one as the new one, and the id of a pending-add record are outside this paragraph and stay as those records have them.

## 6. Backup eligibility

Android system backup/device transfer remains disabled for the human store.

A future **explicit, user-selected encrypted application backup** may include received message content only when:

```text
direction == inbound
AND (state == unread OR state == kept)
```

Standard-v1 backup must not include:

- pending outbound content;
- transport-terminal outbound content;
- read-but-unkept inbound content;
- RAM-only current-session history;
- notification cache/previews as a substitute message archive.

The reason pending outbound is excluded from portable backup is to avoid turning a restored/second device into an implicit delayed-send or replay source. A future portable outbox requires its own acknowledgement/replay design.

## 7. Shutdown and restart

On normal shutdown, crash, Android process death, or desktop UI termination:

Survives:

- pending outbound;
- unread inbound already committed to the human store;
- receiver-kept inbound;
- non-message application state allowed by its own policy.

Evaporates:

- transport-terminal outbound content;
- read-but-unkept inbound content;
- RAM-only rendered conversation content;
- temporary notification/rendering copies.

Restart reconstructs the visible conversation only from the surviving sets plus new live events. It does not ask the daemon/network for historical replay.

One migration is outside this section (A 2026-11-19, ADR-0067 decision 7): the store migration of the Stage 22 release discards the unread and kept rows of a direct conversation whose remote endpoint recorded no key, the second copy of a message where two copies meet because two routes prove to be one identity (which copy stays is STATE.md's schema v14 (d)), every unread contact-card proposal, and every pending outbound row — a payload encoded under the label grammar would be accepted by the transport and dropped by a receiver on that release, so it is not resent — all counted and said once to the person (STATE.md §Migrations, schema v14 (c) to (e)). No other migration discards a row this contract holds.

## 8. Security/privacy invariants

- A remote sender cannot request or force `Keep`.
- `Keep` is a local receiver action after read.
- Read state is never sent remotely in v1.
- Pending outbound storage is not a transport mailbox and does not grant offline reachability to the receiver.
- Deletion of durable message content must remove the application record and any application-owned plaintext that would reconstruct it — indexes, caches, and the database's own structures (its write-ahead log and freed pages): released content is absent from every file of the store after a clean close and after the next open following an unclean one, and while the store is open it leaves the log within a bounded window the store enforces (A 2026-10-07, on rust-ui-dev's SPIKE-008 measurement). Storage-media forensic guarantees below the database — filesystem journals, flash remanence, snapshots, OS backup — depend on the selected filesystem/encryption layer and must not be overstated.
- Logs, analytics, crash reports, notification databases, OS backup, and search indexes must not become shadow message archives.

## 9. Conformance cases

The desktop and Android human clients must share tests proving:

1. outbound message is committed before first send attempt;
2. direct `AcceptedV2` deletes its durable pending copy;
3. failed/no-route/timeout outbound remains pending unless explicitly cancelled;
4. successful broadcast publication deletes its pending copy without rendering a false recipient-delivery claim;
5. inbound is committed unread before normal UI presentation/notification;
6. unread inbound survives process restart;
7. marking inbound read without Keep deletes durable content;
8. receiver Keep after read makes that inbound message durable;
9. sender/application payload cannot set Keep;
10. removing Keep deletes durable content;
11. transport-terminal outbound and read-unkept inbound disappear across restart;
12. explicit backup eligibility includes only unread/kept inbound message content and excludes pending outbound;
13. Android system backup/device transfer contains none of the human message-content store;
14. storage unavailable/full transitions the human endpoint to degraded/offline handling rather than silently claiming unread durability.
15. released content is absent from the store's files (the database and its write-ahead log) after a clean close, after the next open following an unclean one, and within the store's bound while open (`crates/human/store/tests/released_content.rs`; A 2026-10-07).
16. an undone cancel re-commits the cancelled record's `app_message_id`, transport message id, destination selector, media type, payload bytes and attempt count unchanged, durable before the first attempt (A 2026-10-16).
17. a received `contact_card` proposal is offered no Keep, a Keep asked for it is refused, and only Accept makes anything of it durable, in `contacts` (A 2026-10-21, ADR-0059 decision 3);
