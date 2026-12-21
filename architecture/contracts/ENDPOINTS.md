# Local endpoint addressing contract

Status: **architecture contract, transport v2 draft**.

This contract defines Model B: one profile-scoped transport identity / PeerId with multiple independently addressable local application endpoints.

The prose here is normative for **behaviour**. The shapes it describes are also defined as JSON Schema under [`schemas/endpoints/`](./schemas/endpoints/) — normative for **shape**, and carrying an `x-contract.status` that says what each is authoritative about (ADR-0049). Where the two describe the same field they must agree; a disagreement is a bug in whichever one drifted.

## Purpose

A transport profile remains one cryptographic network node:

```text
PeerId P
  |
  +-- EndpointId "human"
  +-- EndpointId "claude"
  +-- EndpointId "automation.build"
```

`EndpointId` is a routing selector inside the node. It is **not** a second PeerId, an organizational role, or an authorization proof. Since ADR-0067 (A 2026-10-28) it is the name of the endpoint's own key pair, derived as a PeerId is; the names in the diagram are the endpoints' local aliases, never what the wire carries.

## EndpointId

**An EndpointId is derived from the endpoint's own Ed25519 public key exactly as a PeerId is from the node's** (ADR-0067, A 2026-10-28): the libp2p identity multihash over the protobuf-encoded public key, written in the canonical base58btc text. Canonical grammar, the PeerId's:

```regex
^12D3KooW[1-9A-HJ-NP-Za-km-z]{44}$
```

Rules:

- 52 ASCII bytes, under every 64-byte ceiling the label grammar met (`ipc/hello`, the payload budgets), so no ceiling moves;
- case-sensitive, one canonical form: the text is a base58btc number, compared byte for byte;
- derived, never chosen, wherever the key can be read: an id written by hand in the retired `id` member is refused as `EndpointIdNotDerived`, an administrative add takes no id, only a key file's name, and creates no endpoint from one written by hand — a `key` value that is not `<EndpointId>.key` is `id_not_derived`, a well-formed name whose file is absent or unreadable `key_missing`, one whose file's header derives another id, or names an id its own key does not derive, `key_mismatch` (`LOCAL-IPC.md`, `admin.endpoints.add`; A 2026-11-25) — and the daemon or embedded host derives the id from the public key in the entry's key file at load. One entry's id is stated and not derived (A 2026-11-24): an entry whose key file is absent or unreadable takes the id its `key` name states (§Configured endpoint set, the key-missing state), so a name written by hand loads an id no key on this node derived — a selector under this node's PeerId that holds a lease and routes and signs nothing, under which no card and no signed claim can exist;
- unique by construction within a node and across nodes wherever the id is derived — two equal ids are one key. A stated id (the key-missing entry of the rule above) may equal one another node's key derives, since nothing derived it here; it still names at most one key, and within the node an id equal to another entry's is refused at load;
- no wildcard endpoint exists;
- no endpoint may be addressed as a broadcast substitute;
- endpoint IDs are peer-asserted routing metadata when received from the network: a remote `source_endpoint` proves that the authenticated PeerId claimed that endpoint, and a signature under the endpoint's key — a contact card's (HUMAN-CHAT.md §Contact card), whose key the receiver checks derives the endpoint — proves the key behind it.

The grammar before ADR-0067 — `^[a-z][a-z0-9._-]{0,63}$`, a lowercase ASCII label of 1 to 64 bytes, "stable while configured, but not cryptographically derived" — is retired without a compatibility window on the owner's word, since no installed base exists: the endpoint-id schema's `1.0.0` stays the wire until the release that builds Stage 22 (plan §30), whose batch writes the endpoint-id and endpoint-config schemas' `2.0.0` with this grammar and entry (`approved` targets until served, ADR-0049), takes a major on every schema that `$ref`s the endpoint-id, moves the direct protocol to `/interweave/direct/3.0.0` and the IPC major to `3` (ADR-0067 decision 7), and regenerates every fixture family that carries an EndpointId; `ipc/hello` takes the id alone, a client resolving its alias from the profile's configuration. What a person or an operator types to pick an endpoint — `human`, `claude`, `fabric-control` — is a **local alias** of the configuration entry and of the clients' command lines: it never reaches the wire, is unique only within the profile and proves nothing. Its grammar is the retired label's, `^[a-z][a-z0-9._-]{0,63}$` (A 2026-11-04: what every alias in use already satisfies and what the command lines and the configuration parse today), unique within the profile across authored and added entries alike, refused by name at configuration load, at the administrative add and at a rename (`AliasInvalid`, `AliasTaken`; over the IPC the add's and `admin.endpoints.set_alias`' refusals `alias_invalid` and `alias_taken`, and a rename reaches an added entry alone, an authored entry's alias being the file's — `LOCAL-IPC.md` §Method catalogue); a client that derives an alias from a name keeps the result inside it — ASCII letters and digits of the lowercased name, every other run one `-`, a leading non-letter or an empty result replaced by a word of the client's, cut so that a `-<n>` suffix on a clash still fits. The complete network route is `EndpointAddress = (TransportIdentity, EndpointId)`.

## Configured endpoint set

A profile may configure at most 64 endpoints. Registration is **configured-only** in transport v2: an ordinary local data-plane client cannot create a new endpoint by choosing an arbitrary name at session/handshake establishment.

Conceptually:

```text
EndpointConfig {
  key: the endpoint's key file name, "<EndpointId>.key"   -- the sealed file <state_dir>/endpoint-keys/<EndpointId>.key, ADR-0067; never a path, never a bare id; the id is derived from the file at load
  alias: local display name, never on the wire       -- ADR-0067
  enabled: bool
  advertise: bool
  allowed_client_kinds: bounded list[string]
  inbound: inherit_profile_trust | static_subset[PeerId]   -- ADR-0067 decision 6: an identity's set lives in the endpoint overlay; an authored static_subset narrows the operator's list; inherit reads the operator's list, never the admission set
  outbound: inherit_profile_trust | static_subset[PeerId]
}
```

Before ADR-0067 the entry carried `id: EndpointId`; an entry by id is refused at load (`EndpointIdNotDerived`), an entry whose key file is missing or unreadable loads in the key-missing state (its lease and routes kept, nothing signed), and the endpoint-config schema follows the Stage 22 batch as the endpoint-id schema does. The key is minted where the endpoint is created — by the client on an identity's creation through the administrative add (`admin.endpoints.add`, IPC 3.0, `LOCAL-IPC.md` §Method catalogue), which takes the name of the key file the client sealed and returns the derived id, or by `transportctl endpoint init --profile <name> [--alias <alias>]` with no daemon, which prints the id for a rendered deployment to record (ADR-0055 decision 4).

**The `key` member is the key file's name, and nothing else** (A 2026-11-19, ruled for the loader's builder). Its value is `<EndpointId>.key`, the name of the file under `<state_dir>/endpoint-keys/`: a reference, not a path — the directory is fixed, and a value with a separator, a `..` or any other shape is refused — and not a bare id. With the file present, the id is derived from the public key in the file's header and must equal the name's stem; a file whose header derives another id than the stem, or names an id its own key does not derive (a file sealed under a label is one), is refused at load by name (the header-mismatch refusal, in both shapes), since one of the two was written by hand — the refusal of an entry written in `config.yaml`, an entry the overlay added loading key-missing with the cause `mismatch` instead (the next paragraph; A 2026-12-13). With the file absent or unreadable, the stem is taken as the id after the full grammar check, the decode of the multihash included, and the entry loads in the key-missing state: its lease and routes stay, it signs nothing. So an entry names its id whether or not its key can be read, which the key-missing state needs, and a hand-written name loads an endpoint whose key nobody on this node holds — what ADR-0067 already says of a lease, which proves no possession. `EndpointIdNotDerived` is the refusal of an entry with the retired `id` member and of a `key` value that is not `<EndpointId>.key`. Reading a key file at load reads its public part alone: no transport process unseals an endpoint key or signs with one.

**The load says which entries are key-missing, and why** (A 2026-12-13). For each entry it loads in the key-missing state, written in `config.yaml` or held in the overlay's `added` member, the daemon or embedded host writes one log line at `warn` carrying the EndpointId, the alias and one cause of a closed set: `absent` (no file, or no `endpoint-keys/` directory), `not_private` (the file or its directory is open to another account, is a link, or is not a regular file), `unreadable` (the read failed, or the file is over the record's size bound), `record` (the header is no record this build reads) and `mismatch` (an entry the overlay added, whose key file's header now derives another id or carries an id its own key does not derive). The last is an added entry's alone. An entry written in `config.yaml` with such a file is refused at load, one of the two having been written by hand; the add refused such a file as `key_mismatch`, so at a later start the file was replaced after the add, and the start goes on with the entry key-missing, since the overlay is nobody's to mend by hand and a refusal would stop every other endpoint for a key the transport does not use. The line carries nothing read from the file, the id that file derives included, and no path; it is written once for an entry at a load, so a load writes no more of them than the endpoint set has entries. The line is written where the start composes the endpoint set, `config.yaml`'s entries with the overlay's applied, in the start the daemon and the embedded host share, and not at a finished start: a start refused after that composition, by a conflict the overlay brings or a substrate that does not come up, has written it, since what it says of the key is as true then and the operator is reading the log. A start refused before the composition writes no such line, the set not having been composed, and that is every refusal up to it, whichever host, these among them: on either host a profile that does not load or is of the other host's deployment, a profile lock another process holds, a marker above this build's, and a trust or endpoint overlay that cannot be trusted; the node's identity key and the IPC sockets among the daemon's; and among the embedded host's the finishing of the first identity (M3), a document with no enabled identity (`AndroidNoIdentity`), an availability overlay that cannot be trusted and an executor that cannot be built. It refuses nothing and changes nothing of the state: the daemon starts, and the entry keeps its lease and routes. The cause is the line's reason for being. `absent` is what a restore onto fresh state leaves and what the recovery flow already said (`IDENTITY-RECOVERY.md`, restore item 12), but where the key directory's own state gives another cause: a fresh state whose `endpoint-keys/` is a file, or a directory that is not private, loads as `not_private` until that is mended; `not_private` on a key at filesystem custody, where the file's mode is all that guards the secret, means another account could read it, and the start is otherwise the same as with every key read.

**A key sealed under a label is adopted, and no program rewrites `config.yaml`** (A 2026-11-19, ADR-0067 decisions 3, 4 and 7). A release before Stage 22's kept an identity's key as `<state_dir>/identity-keys/<label>.key`, and the file's header names that label, so the directory is not renamed: `transportctl endpoint adopt --profile <name> --alias <label>`, offline as `endpoint init` is and at filesystem custody alone, reads that file, writes `endpoint-keys/<EndpointId>.key` with the derived id in its header, synced before the old file is removed, and prints the `key` value and the alias for the entry; run again after an interruption between the two files it finishes and mints nothing, and it refuses a record under the Keystore's custody by name. On Android the header is the seal's associated data, so the embedded host re-seals at the app's first start of that release, in process, and the profile there is composed, not authored: the app's own document, which the app replaces at the three moves of the next paragraph and at no other. An endpoint that was no identity — the Claude bridge's, a command-line client's, an automated client's — had no key in any release before Stage 22's, ADR-0063 having keyed identities alone, so there is nothing to adopt for it: its key is minted by `transportctl endpoint init --profile <name> --alias <label>`, and its id is new, which every counterparty that addressed the label must be told. `endpoint adopt` given an alias with no `identity-keys/<label>.key` refuses by name and names `endpoint init`; it never mints, so that a mistyped alias cannot silently make a new identity where an old one was meant. A start on a profile whose entry still carries `id` is refused, `EndpointIdNotDerived`, and the refusal names, for each such entry, the one command that applies and the entry to write — `endpoint adopt` where `identity-keys/<label>.key` exists, `endpoint init` where it does not, the loader telling the two apart by the file's presence alone and reading nothing of it; the person, the operator or the deployment's renderer writes the entry. No InterWeave program rewrites an authored `config.yaml`, at that release as at any other, and no package step edits a person's file.

**On Android the profile document is the app's own, in two forms, and the app replaces it at three moves** (A 2026-11-21, ADR-0067 decisions 4 and 7, ADR-0061 decision 1). Nobody authors `config.yaml` on the phone: the app writes it, and it opens with the first-run marker line (`EMBEDDED_DOCUMENT_MARKER`, `profile-config`), which is what says so. No endpoint key exists before the person creates or restores the node — a key is minted where its endpoint is created (ADR-0067 decision 4), and a restore onto fresh state brings no endpoint key back (ADR-0063 decision 1) — while the document is read before that, for the onboarding state, for the unlock policy every seal reads and for the log level. So it has two forms. **Form 1**, no identity yet: no endpoint entry, no `runtime.android.endpoint` and no `default_direct_endpoint`; it loads and validates, and a start on it is refused by name, `ConfigError::AndroidNoIdentity`, which the embedded host's start raises when `runtime.android.endpoint` is absent or the composed set holds no enabled identity — any one of them, not the one the field names, since the first identity may be turned off once another is enabled (ADR-0061 decision 7), and an overlay write that would leave none enabled is refused as that start would be. **Form 2**: form 1 with the first identity's entry — `key: <EndpointId>.key`, `alias: human`, enabled, `advertise: false`, the human client's kind alone — `runtime.android.endpoint` that EndpointId, and `default_direct_endpoint: human`. The moves, each a replace of the whole file and together the app's writes of it: **M1**, no document to form 1, at the app's provisioning before Welcome; **M2**, an earlier release's document — the marker with an entry by `id`, `id: human` being the one every such release wrote — to form 1, in the same call, before any load and reading no key; **M3**, form 1 to form 2 once the first identity's key is sealed — minted at onboarding in the step that seals the node's seed, or re-sealed from the earlier release's key as the paragraph above says — a start that finds form 1 beside a sealed first key finishing M3 with that key's id and minting nothing. M3 given the id the document already names changes nothing, and given another id it is refused. A document that opens with the marker and is neither form for its profile is refused by name and left as it is: M3 converts form 1 alone, an earlier release's document being M2's, which runs first. Every move is refused on a document that does not open with the marker: someone wrote that one, so it stays as it is and is refused at load as an authored one is (`EndpointIdNotDerived` for an entry by id). The first identity on the phone is therefore an entry of `config.yaml`, as the desktop's is, and not one of the overlay's `added` (ADR-0061 decisions 1 and 7: it is turned off, not removed), and a person's choice on Android is kept in an overlay or in the store and not in this file, so that a replace loses none.

**An endpoint overlay keyed by a label is carried over to the id by the step that makes the id, and the loader maps nothing** (A 2026-11-22, ADR-0067 decisions 4 and 7; the overlay is ADR-0028's). Every release before Stage 22's keyed the endpoint overlay's `enabled` member, and named its `default`, by the label — `{"enabled": {"claude": false}}` is such a file, and those two members are all such a release wrote — and the label is now an alias, whose endpoint has an id that file has not held. The overlay is authorisation and the transport's own state, which nobody authored, so a program carries it and that is no rewrite of an authored file; the step that carries is the one that knows both the label and the id. `transportctl endpoint adopt --profile <name> --alias <label>` and `transportctl endpoint init --profile <name> --alias <label>`, offline as they are, move `enabled.<label>` to `enabled.<id>` and a `default` of `<label>` to `<id>`, by the overlay's own atomic write, in the run that writes the key file. `adopt` carries after the new key file is read back and before the old one is removed, so that the old file still tells a run after an interruption that work is left. `init` run again under the same alias after an interruption mints nothing and ends with the label's members on the id of the one key file the first run made; how it finds that file is the builder's, the outcome is the rule. Either command given an alias an entry already carries — the entry written by hand before the carry ran — carries to that entry's id and mints nothing. A carry that finds no member under the label does nothing, so a run after it finished changes nothing; one that finds `enabled.<label>` and `enabled.<id>` both present and different refuses by name (`EndpointOverlayError::CarryConflict`) and writes nothing, since the command cannot say which of the two the operator meant. An `init` without `--alias` carries nothing. On Android the carry is M3's of the paragraph above, in process, in the move that writes form 2, the alias `human` and the id the sealed first key's, and a start that finds form 1 beside a sealed first key finishes the carry as it finishes M3; no release before Stage 22's had a caller that wrote either member on a phone, so that carry finds nothing in practice and is there so that the rule below never leaves a phone with a refusal and no command.

At load the overlay is judged by the derived grammar. A key of `enabled`, or a `default`, that is no EndpointId and is the alias of a configured entry is refused, by a refusal of its own (`EndpointOverlayError::LabelMember`, `profile-config`) that names the key and the command which, run, ends it; it is not read as an id, not mapped to the alias's id by the loader and not dropped — dropped, it would bring back enabled an endpoint the operator turned off, and normalisation does not undo a disable. A key that is no EndpointId and matches no configured alias is a retired endpoint's: it leaves at normalisation as an unconfigured id's does, reported in the same list (`Normalised::LabelWithoutAliasDropped`), and nobody is asked to remove the file. So form 1 on the phone, which configures no alias, refuses nothing, and a reader that writes nothing leaves the label in the file for M3. An operator who mints the endpoint under another alias than the label it had has made another endpoint, and the label's disable does not follow it: the label then matches no alias and leaves as a retired one's, and the disable is theirs to set again on the new id.

**An alias is resolved by the client, over the authored entries and the overlay's added ones** (A 2026-11-19). A client's `--endpoint` and `default_direct_endpoint` in `config.yaml` take an alias or an id — the two grammars cannot collide, an alias being lowercase and an id beginning `12D3KooW` — and every client resolves through the profile configuration's own readers, over `config.yaml` and the endpoint overlay's `added` member alike; an alias that resolves to nothing, or one given against a configuration that does not load, is a refused start named for the alias, never a hello sent with it. Resolving reads no file under `endpoint-keys/` and writes nothing in the profile (A 2026-11-21): an entry names its id in its `key` value, so a client needs no key to resolve one, and reading a key file's header, with the header-mismatch refusal, is the daemon's and the embedded host's load alone; a client that reads the overlay leaves it as it found it. The overlay's `default` stays keyed by id.

**Trust is per endpoint** (ADR-0067 decision 6): each endpoint's `inbound` and `outbound` subset is its own trusted set, the person's trust acts being the identity in front's; the node's allow-list (ADR-0028: `trust.allowed_peers` plus the overlay's added minus its revoked, bounded by `MAX_ALLOWED_PEERS`) is the **operator's list**, written only by an endpoint-less `admin.trust.set` or `transportctl trust allow|revoke`; an **identity's set** lives in the endpoint overlay (`<state>/endpoint-overlay.json`, ADR-0028, which gains two top-level members, `inbound` and `outbound`, each a map from EndpointId to a list of PeerIds written sorted with no PeerId twice: `[]` is a set the endpoint owns and that is empty, an absent id is no own set, and an id stands in both members or in neither, a file naming it in one alone being refused at load; a list naming a PeerId twice is refused at load by name, and one that is unsorted without a repeat is read as the set it names and written sorted at the next write; an entry of the overlay's `added` member carries no `inbound` or `outbound` field, an added endpoint's trust being its overlay set alone, `[]` at the add, and a file whose added entry carries one is refused at load, as is one whose added entry takes an id an authored entry holds or an alias any other entry holds, and one whose added entry's id stands in neither member, the refusal naming the id (A 2026-11-24: "an absent id is no own set" is an authored endpoint's case, the add writing `[]` in both members, so such a file is a hand edit that the loader neither reads as inheriting nor repairs); and all endpoint sets together, both members counted, hold at most 4 × `MAX_ALLOWED_PEERS` rows, 16384, FATAL at start past it and a crossing write refused by name — A 2026-11-22), written by the human client for every identity through the endpoint dimension of those methods (an optional member of their IPC 3.0 params, built by Stage 22; `LOCAL-IPC.md` §Version negotiation and phases) and on Android through the embedded host, the authored first identity's seeded at the client's first run on the Stage 22 release (the authored subset if any, else the operator's list at that moment; until that run the authored entry reads the operator's list, as before); a row of an endpoint's overlay set is the client's write, the seed included, so the endpoint dimension of `admin.trust.list` reports every such row `administered` and `persisted: true` and carries no origin of the seed — after it the configuration no longer decides that set (A 2026-11-04; `LOCAL-IPC.md` §Method catalogue, the endpoint dimension) — while an endpoint with no overlay set answers its effective set as derived, an authored `static_subset`'s rows `configured` and an inheriting endpoint's the operator's rows with their own sources, so an operator reads what the endpoint admits; the **admission set** at the connection is derived by the transport at load and on every overlay write as the union of the operator's list and every endpoint's overlay set (an identity's, or any endpoint the operator gave one), bounded as one set by `MAX_ALLOWED_PEERS` (FATAL at start past it, a crossing write refused by name), never stored or maintained by a client. At the route an endpoint's effective set is its overlay set when the overlay carries one, else an authored `static_subset` (which narrows the operator's list and admits nothing beyond it), else under `inherit_profile_trust` the operator's list and never the admission set — so an endpoint that is no identity (an automated client's, a rendered profile's) trusts what the operator trusts and nothing a person trusted in an identity, and an endpoint-less call reaches every inheriting endpoint and no identity. So endpoint policy still never authorizes a PeerId the profile rejects, a peer in the admission set may connect, whether an endpoint's set or the operator's list holds it, and stays connected until a write removes it from the last set that held it (ADR-0067 decision 6, A 2026-11-19), and an endpoint that does not trust it refuses its route with the same coarse rejection the inbound routing order below gives at its endpoint inbound policy step (step 6; steps 5 to 7 all answer with that one rejection), never an oracle. Broadcast admission, subscription and the ingress bucket stay the node's.

`allowed_client_kinds` is an accidental-misbinding guard, not authentication. On desktop the same-OS-user residual threat remains governed by the IPC security model. Android embedded mode treats this field only as in-process configuration hygiene.

## Default direct endpoint

A profile may configure zero or one `default_direct_endpoint`.

A direct request with no explicit destination endpoint means:

```text
route to the receiver profile's configured default_direct_endpoint
```

It never means "fan out to every local client".

The default must reference an enabled configured endpoint, by its alias or its id in `config.yaml` and by its id in the endpoint overlay (§Configured endpoint set). If no default exists, or the default endpoint has no active local lease, the remote request receives the same coarse `no_route` rejection used for unknown/unavailable/endpoint-policy-denied routes.

## Local endpoint lease

Every direct-capable `LocalDataSession` that sends or receives direct messages owns at most one exclusive endpoint lease. Desktop binds that session to one IPC connection; Android embedded mode binds it to the foreground-service/runtime session.

Properties:

- lease is bound to one local data-plane session (one IPC connection on desktop; one embedded session generation on Android);
- malformed EndpointId -> local `InvalidArgument` (reachable on the IPC surface for a claim within `ipc/hello` 1.2.0's 1–64-character bounds that breaks the grammar — outside the bounds the frame itself is refused at parse; an embedded binding's claim is a typed `EndpointId` and is always well-formed, so the IPC wire test is the row's proof; A 2026-10-01);
- configured endpoint absent -> local `EndpointUnknown`;
- configured endpoint disabled -> local `EndpointDisabled`;
- configured `allowed_client_kinds` mismatch -> local `EndpointClientKindDenied`;
- ungranted capability/connection authorization -> local `CapabilityDenied`;
- at most one live connection owns an EndpointId at a time;
- duplicate claim -> `EndpointInUse`;
- lease disappears immediately on local-session teardown/revocation; desktop additionally uses IPC disconnect or bounded negotiated keepalive expiry; Android uses foreground-service/process session lifetime;
- no message buffering is created while an endpoint is unleased;
- reconnect/recreate performs a new local-session establishment and obtains a fresh opaque 128-bit local lease epoch; the value must not repeat across daemon restart/reconnect within any practical stale-route lifetime;
- ordinary remote messages can never create, steal, transfer, or enable an endpoint lease.

Desktop administration uses the separate admin IPC socket and `admin.endpoints`; Android embedded mode uses a distinct in-process `LocalAdminPort` that is never handed to remote-event/message handlers. In neither mode can a data-plane session grant itself administrative authority.

## Direct destination

Transport v2 represents a directed destination as:

```text
DirectDestination {
  peer: TransportIdentity,
  endpoint: EndpointId?   // absent => remote default endpoint
}
```

The sending local data-plane session's active endpoint lease supplies the required `source_endpoint`; callers cannot spoof another local endpoint.

## Inbound routing order

For an authenticated direct request:

1. authenticate remote PeerId through Noise;
2. apply profile `PeerTrustPolicy`;
3. validate bounded frame/header/message-ID fields sufficiently for safe admission and apply the mandatory per-source-PeerId/global direct ingress token buckets; overflow returns coarse `overloaded`;
4. validate remaining endpoint/media/payload bounds and protocol version, then construct the accepted-message dedup key and content fingerprint; on positive hit return the stored `AcceptedV2(resolved_endpoint)` without re-enqueue; otherwise atomically acquire/join the bounded in-flight reservation for that key (matching duplicates share the owner result; fingerprint conflicts fail);
5. reservation owner resolves destination endpoint: explicit endpoint or configured default;
6. apply endpoint inbound policy as a narrowing filter over profile trust;
7. require an active exclusive local lease for that endpoint;
8. require capacity in that endpoint owner's bounded local event queue;
9. enqueue exactly one normalized `MessageReceived` event to the owning local data-plane session;
10. store the positive dedup entry with resolved endpoint;
11. only then send transport `Accepted`.

If endpoint resolution/policy/lease steps 5-7 cannot produce a local route, the wire response is the coarse `no_route` rejection. Queue admission failure at step 8 returns coarse `overloaded`, not `Accepted`. Local diagnostics retain bounded reason classes (`endpoint_unknown`, `endpoint_offline`, `endpoint_policy`, `endpoint_overloaded`) without disclosing endpoint existence/policy detail remotely.

`Accepted` therefore means the remote daemon admitted the message into the bounded local event queue of the resolved endpoint. It still does not mean the human, Claude instance, or other application processed it. All endpoint no-route branches emit the same coarse code/response shape through a shared encoder. The transport does not claim constant-time endpoint-policy evaluation; timing differences remain a residual oracle available only to an already trusted peer and are bounded by mandatory per-PeerId direct ingress rate limits.

## Outbound routing order

For `send(destination, payload)`:

1. caller must own an active endpoint lease or receive `EndpointNotRegistered`;
2. validate the optional remote EndpointId grammar; malformed/noncanonical endpoint input is `InvalidArgument`;
3. local endpoint outbound policy is applied; a destination excluded by that narrowing policy returns `UnauthorizedPeer` locally;
4. profile outbound `PeerTrustPolicy` is applied;
5. self PeerId is rejected as `InvalidArgument`;
6. ConnectionManager resolves/dials under existing trust/backoff/global-limit policy;
7. direct protocol v2 carries the caller's leased `source_endpoint` and requested optional `destination_endpoint`;
8. remote `Accepted` includes the endpoint that actually accepted the message; before the result is cached/surfaced, the sender validates the response message ID, EndpointId length/grammar, and (for explicit routing) exact equality with the requested endpoint. Invalid remote metadata is `ProtocolViolation` and does not become tool/UI metadata. A response stream that ends with no bytes is not invalid metadata but the exchange not completing — the remote read the request and never answered — and is `PeerUnreachable`, in TRANSPORT.md's outcome-unknown class (`transport/libp2p/DIRECT.md` §Response byte layout, A 2026-10-26).

A caller cannot select a different `source_endpoint` field in command arguments.

## Deduplication

The normalized direct accepted-message dedup key is based on the **wire destination selector**, not the receiver's current default:

```text
(
  mode=direct,
  source_peer,
  source_endpoint,
  destination_selector = Explicit(EndpointId) | Default,
  message_id
)
```

A successful cache entry stores the first `resolved_destination_endpoint` plus **DirectContentFingerprintV1**; `sent_at_ms` is excluded. The fingerprint is fixed for cross-implementation fixtures:

```text
domain = UTF8("interweave/direct-content-fingerprint/v1\0")

canonical =
  domain ||
  media_present:u8 ||
  [media_len:u16be || media_ascii] ||   # only when media_present = 1
  payload_len:u32be ||
  payload_bytes

fingerprint = SHA-256(canonical)
```

Rules: `media_present` is exactly `0` or `1`; an absent media type uses `0` and has no media-length field; a present media type uses `1`, must be 1..128 printable ASCII bytes (0x20..0x7E — the bound the schemas pin and the decoders enforce, A 2026-10-08), and includes its two-byte big-endian length. Empty media type is invalid rather than an alias for absence. Payload length is the exact byte length before the payload. No JSON, UTF-8 normalization, endpoint fields, message ID, or timestamp participates.

Golden vector, re-frozen by ADR-0047 and held with its edge cases in
[`fixtures/direct-v3/direct-content-fingerprint-v1.json`](../../fixtures/direct-v3/direct-content-fingerprint-v1.json),
which `tools/checks/verify_fixture_vectors.py` recomputes — including this copy:

```text
media_type = "text/plain"
payload    = UTF8("hello")
SHA-256    = d73342f033f00fca9c4ffcced6f9e6debaeb53e3743049ee9aaf227a55f9bf15
```

After the request passes current trust/structural/direct-ingress rate admission, a duplicate accepted request within TTL is handled as follows:

- matching fingerprint -> return `AcceptedV2` with the same stored resolved endpoint and do **not** enqueue another local event, even if the endpoint disconnected or the profile default changed;
- different fingerprint under the same dedup key -> reject as a duplicate-ID/content conflict (`malformed` on the coarse wire, detailed only locally).

This prevents admitted retries from being rerouted to a different local application and prevents one idempotency key from silently aliasing two different message bodies. A retry rejected by the current direct-ingress token bucket receives coarse `overloaded` before dedup lookup; that rejection neither removes nor rewrites an existing positive dedup entry, so a later admitted retry can still receive the stored acceptance without a second enqueue. Concurrent same-key requests are serialized by a bounded in-flight reservation so at most one local enqueue can occur. Reservation capacity is aligned with direct in-flight admission: **128 global / 8 per source PeerId by default, ceilings 512 / 32**. Those budgets count outstanding **requests**, not distinct keys: an attached waiter holds a response channel until the owner's admission resolves, so it is state the sender chose to make this daemon hold and is charged for exactly as the owner is. Releasing a key returns the owner's and every waiter's share together. Per the ADR-0019 amendment of 2026-08-27, holding the waiter's response channel binds from the stage whose admission yields; a synchronous admission may treat the branch as unreachable but must not answer it as exhaustion. The charging and release rules in this paragraph are unaffected and bind in every stage. Counting keys alone would leave one reserved key able to accumulate unbounded waiters — SPIKE-002/A11 measured 39 attached with zero refusals before this was stated. Capacity exhaustion rejects the new request as coarse wire `overloaded` / local `Overloaded`; it must not fall through to a second enqueue path. Rejected/no-route requests are not positive acceptance records: matching in-flight waiters receive that rejection, then the reservation is removed, allowing a later retry to succeed after route recovery. After the bounded dedup TTL expires, the transport no longer promises retry idempotency for that ID.

Including `source_endpoint` prevents a message ID collision between two endpoints on the same authenticated peer from suppressing an independent delivery.

## Direct MessageReceived event

Transport v2 direct events contain:

```text
MessageReceived {
  message_id,
  mode: direct,
  source_peer,
  source_endpoint,
  destination_endpoint,   // resolved local endpoint, never absent
  payload,
  received_at,
}
```

Broadcast events do not acquire endpoint routing metadata. Broadcast remains ChannelId-scoped and is delivered according to local join references. Consequently, two local endpoints sharing one PeerId are intentionally indistinguishable as **transport-level broadcast originators**; a human/app protocol that needs author/service provenance must carry and authenticate it above the transport. A private reply to a broadcast cannot infer the originating EndpointId from transport metadata and must use an explicit/out-of-band/directory-selected endpoint or the remote default.

## Reply routing

A local reply route for a direct inbound event contains:

```text
remote_peer = source_peer
remote_endpoint = source_endpoint
local_endpoint = destination_endpoint
```

A reply is allowed only while the replying local data-plane session still owns the same `local_endpoint` lease. The reply uses that leased endpoint as the source and sends to the original remote source endpoint.

A stale token or route must never silently fall back to the profile default endpoint or another local endpoint.

## Endpoint directory

Transport v2 defines an optional remote endpoint-directory capability, specified in `transport/libp2p/ENDPOINTS.md` and ADR-0031.

Important properties:

- trust-gated direct control protocol, not GossipSub;
- lists only endpoints with `advertise: true` **and an active local lease** — `advertise` being the effective value, the endpoint overlay applied over the authored configuration (ADR-0028 A 2026-10-21; added 2026-10-21 with ADR-0061, which turns a human identity's advertisement off through that overlay);
- maximum 32 advertised endpoints per response;
- endpoint identifiers only: no human name, avatar, role, prompt, application payload, or permission claim;
- results are advisory and short-lived;
- a caller may send to an out-of-band EndpointId without first querying the directory;
- directory support is not required for endpoint-addressed delivery itself;
- directory requests are rate/concurrency bounded independently of direct-message requests. The per-peer rate is a **pre-trust** budget: it is charged for every syntactically valid query that reaches the handler, refused ones included, because an infrastructure-only connection can open a directory substream and the in-flight bound caps concurrency rather than frequency. An allowance granted to a peer already found data-plane trusted is a separate concept and is not this one;
- remote directory data is validated before cache/tool/UI use: >32 entries, invalid EndpointId grammar, or duplicates are `ProtocolViolation` — each of which is an answer that arrived; a response stream ending with no bytes is the remote not answering, `PeerUnreachable`, never `ProtocolViolation` (`transport/libp2p/ENDPOINTS.md` §Endpoint directory protocol, A 2026-10-26); valid unsorted unique lists are sorted locally; `ttl_ms` is clamped to the local/hard 5-minute ceiling and freshness starts at local receipt, while `generated_at_ms` is diagnostic only.
- `advertise: false` controls directory listing only; if such an endpoint is selected explicitly or as the profile default and accepts a direct message, normal direct-protocol routing metadata/acceptance may reveal that route to the communicating peer.

## Endpoint-specific authorization

Endpoint policy is an intersection:

```text
admitted(peer, endpoint)
  = profile_trust(peer)
    AND endpoint_policy(peer)
```

No endpoint configuration can widen profile trust.

For privacy, a trusted peer denied by an endpoint-specific inbound policy receives `no_route`, not an oracle that confirms the endpoint exists but is forbidden.

## Human identity and application semantics

A human client may maintain application data such as:

```text
Contact {
  display_name,
  peer,
  endpoint,
  avatar,
  verification_state,
}
```

That mapping is outside this transport contract. The transport never asserts that `PeerId + EndpointId` is a particular person, employee, agent, or application role.

## Persistence

Transport-owned persistent endpoint state is configuration only. Active leases, remote directory results, reply routes, and endpoint availability are runtime state.

The daemon does not persist application messages for an offline endpoint. ADR-0044 permits the first-party human application to retain only pending outbound, unread inbound, and receiver-kept-after-read inbound content above the transport boundary; that application state is not an offline network mailbox.

## Resource limits

Defaults / ceilings:

| Resource | Default | Ceiling |
|---|---:|---:|
| configured endpoints/profile | 64 (no per-profile key; the schema's `max=64`, `MAX_ENDPOINTS`; corrected 2026-10-21 with ADR-0061 from a default of 16 nothing held) | 64 |
| advertised endpoints | 16 | 32 |
| EndpointId | 64 bytes | 64 bytes |
| endpoint-directory cache TTL | 60 s | 5 min |
| endpoint-directory queries/peer/minute | 12 | 60 |
| endpoint-directory inflight/profile | 16 | 64 |
| one endpoint lease per local data-plane session | 1 | 1 |
| direct dedup reservation/global | 128 | 512 |
| direct dedup reservation/source peer | 8 | 32 |

Existing per-session event-queue and direct-send concurrency limits continue to apply. Desktop maps these to IPC-client limits; Android maps them to the embedded local-session adapter.

## Versioning

Endpoint addressing is a **transport contract major-version change** from v1 to v2 and a local IPC major-version change from v1 to v2. The derived EndpointId is a second one of each, from v2 to v3, with the Stage 22 release (ADR-0067 decision 7 and its A 2026-11-24; ADR-0030, A 2026-11-19 and A 2026-11-24; `TRANSPORT.md` §Versioning; `LOCAL-IPC.md` §Version negotiation).

The direct wire protocol is `/interweave/direct/3.0.0`, the protocol of the derived EndpointId (ADR-0067 decision 7; `transport/libp2p/DIRECT.md` §Selected primitive). `/interweave/direct/2.0.0`, which carried the label grammar, is retired with the Stage 22 release and is not spoken beside it: a node on either side of that release fails the other at protocol negotiation, by name. No release implemented `/direct/1.0.0`, and no compatibility with an older direct protocol may be used as an implicit fan-out escape hatch.

Endpoint-directory protocol versioning is independent from direct protocol versioning.

## Required conformance cases

- two local endpoints on one PeerId receive only explicitly/default-routed direct traffic intended for them;
- endpoint handshake error mapping is exact: malformed=`InvalidArgument`, absent=`EndpointUnknown`, disabled=`EndpointDisabled`, kind mismatch=`EndpointClientKindDenied`, capability denied=`CapabilityDenied`, collision=`EndpointInUse`;
- disconnect makes the endpoint unavailable immediately and creates no queue;
- peer-only destination resolves exactly one configured default endpoint;
- no default -> coarse remote `no_route`;
- endpoint-specific allowlist is the endpoint's own trusted set: an authored subset never widens the operator's list, an identity's overlay set is an admission source of its own, and the admission set is the union the transport derives from both (ADR-0067);
- source endpoint is taken from the local-session lease, not caller-controlled payload/params;
- reply routes back to the original remote source endpoint;
- stale reply token never falls back to another local route;
- directory lists only active advertised endpoints and respects trust;
- endpoint directory can be disabled while explicit endpoint sends continue to work;
- same PeerId using the same `message_id` from two source endpoints yields two independent deliveries;
- DirectContentFingerprintV1 fixture is byte-identical across implementations and reservation overflow returns overload without a second enqueue;
- an offline human endpoint has no daemon-side message backlog.
