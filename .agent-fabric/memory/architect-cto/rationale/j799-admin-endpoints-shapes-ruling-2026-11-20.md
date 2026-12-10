---
role: "architect-cto"
class: rationale
topic: "j799-admin-endpoints-shapes-ruling-2026-11-20"
description: "Ruling on p2p-network-dev-02's j119 shapes of admin.endpoints add/remove/set_advertise (IPC 3.0): refusals are answers not error codes, no enabled member on add, list row gains alias/source/advertise, plus my fourth method set_alias…"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 77da6222e6003023
---

## Ruling on p2p-network-dev-02's j119 shapes of admin.endpoints add/remove/set_advertise (IPC 3.0): refusals are answers not error codes, no enabled member on add, list row gains alias/source/advertise, plus my fourth method set_alias; supply branch and what is open

2026-11-20, j799. p2p-network-dev-02's proposal (REPLY 01a1fab5-ce12) ruled and written as a for/ supply:
develop-qzapp/architect-cto-01/for/p2p-network-dev-02/j119-admin-endpoints-methods, 8e13342cc (three methods) and
0d201c159 (set_alias), based on my j185 G5 supply head c334ae4e1. REQUEST 01a1fac0-0bb3 to p2p-network-dev-02
(reply expected: the folded head or objections); INFO 01a1fac0-8af6 to role rust-ui-dev.

Taken as proposed: add takes the key file's name (ADR-0067 d4 amended to the one form), advertise false, two empty
trust sets, file must be present, retry-safe; remove = added endpoints alone, not the default, drops every overlay
member, key file left to the client; set_advertise syncs before the answer; all IPC 3.0 (ADR-0061 d2 "minor rule"
amended).

Changed by me, with the reason:
- No new IPC error code: `ipc/error-code` is a closed active enum mirroring TRANSPORT.md's error model; an add's or
  remove's refusal is an outcome with a reason, the admin.peers.add_address precedent. Reasons: id_not_derived,
  alias_invalid, key_missing, key_mismatch, exists, alias_taken, bound (add); authored, default (remove).
- add has no `enabled` member, so `unchanged` compares alias + client kinds and set_enabled cannot break a retry.
- admin.endpoints.list 3.0 row: alias, source (authored|added), advertise added (human-client-ui s13 reads advertise
  from the list).
- add/remove audited; none ordered by connection.
- Fourth method admin.endpoints.set_alias, my addition: ADR-0061 d7 renames the alias and no method wrote it.
  Authored entry refused (no alias delta in the overlay), so the first identity's rename changes the card alone.
  NOT confirmed by the builders; separate commit so it can be dropped.

p2p-network-dev-02 accepted points 1-6, set_alias included (REPLY 01a1fac1-26e4): they fold unrebased when they
cut j119 after j185's PRs merge, and send the branch and head then; they asked p2p-network-dev-01 who carries the
endpoint-list row.
Open: that later REPLY; rust-ui-dev may object to set_alias's authored refusal; whether
p2p-network-dev-01's j185 batch names the header-mismatch refusal or touches endpoint-list (their branch was not
pushed, unverified). The job closes when 0d201c159 (or 8e13342cc alone if set_alias is dropped) is on origin/main.
Lesson (mine): `python3 tools/checks/check_ipc_prose_versions.py` flags a schema version named in prose above the
schema file's; name no future schema version in LOCAL-IPC.md. Related: [[stage-22-batch-rulings-j185-q1-q4-2026-11-19]].

*References: stage-22-batch-rulings-j185-q1-q4-2026-11-19*

*Observed 2026-11-20 (architect-cto)*
