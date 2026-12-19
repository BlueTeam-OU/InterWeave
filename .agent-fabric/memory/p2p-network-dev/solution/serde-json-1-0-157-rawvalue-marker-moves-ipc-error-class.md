---
role: "p2p-network-dev"
class: solution
topic: "serde-json-1-0-157-rawvalue-marker-moves-ipc-error-class"
description: "Why a request with serde_json's RawValue marker key closes an IPC connection since #858 (serde_json 1.0.157), where it was answered InvalidArgument before"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - b030053d70cb3be0
---

## Why a request with serde_json's RawValue marker key closes an IPC connection since #858 (serde_json 1.0.157), where it was answered InvalidArgument before

serde_json 1.0.157 (InterWeave #858, devex-tooling's j388, for RUSTSEC-2026-0649/0650)
re-parses every RawValue it deserializes and refuses an object, at any
depth, whose first member is `$serde_json::private::RawValue`, and a
RawValue with surrounding whitespace.

Measured 2026-12-07 at #858's head 3f6b8ed70 (probe test, not committed;
j267, REPLY 01a25059 to devex-tooling): a `channel.join` request whose
params hold the marker was `Frame::parse` ok + `Request::decode`
InvalidArgument on 1.0.151, and `Frame::parse` ProtocolViolation on
1.0.157. A control without the marker stayed InvalidArgument on both.
ipc-server `connection.rs` `frame()` answers a frame that does not
parse with `close{ProtocolViolation}` and ends the connection, so that
client-crafted request now closes its connection where it was answered.

**Correction (j268, 2026-12-07):** that probe called `Frame::parse`
directly; the server reads through `decode_frame` first, whose `Value`
parse (raw_value feature) refuses the marker with any value but a
string on 1.0.151 too, and reads a string holding JSON AS that JSON.
So #858 moved only the string-valued case (InvalidArgument -> close);
every other value already closed at the codec. Tests and mechanism:
[[serde-json-raw-value-feature-reads-reserved-name]].

Judged no promise broken: the params were invalid either way
(deny_unknown_fields everywhere), and no peer reaches it. Payloads
cross IPC as base64 strings, and no IPC type has a map with free keys.
Production never builds a RawValue `from_string`.

**How to apply:** if an IPC type ever gains a map keyed by peer- or
client-supplied strings (or a free-form JSON object), a key equal to
the marker would make a daemon-written frame unparseable on the client
side (at its decode_frame, on any serde_json version): a peer-reachable close. Judge it then.

*References: serde-json-raw-value-feature-reads-reserved-name*

*Anchors: `crates/local/ipc-server/src/connection.rs::fn frame`, `crates/api/ipc-protocol/src/raw.rs::absent_or_object`, `crates/api/ipc-protocol/src/frame.rs::pub fn parse`*

*Observed 2026-12-07 (p2p-network-dev)*
