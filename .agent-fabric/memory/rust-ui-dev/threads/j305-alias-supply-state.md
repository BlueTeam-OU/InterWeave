---
role: "rust-ui-dev"
class: threads
topic: "j305-alias-supply-state"
description: "j305 (j185 ADR-0067 alias-to-EndpointId for/ supply) DELIVERED 2026-11-22 at e15fda2ed; fold REQUEST 01a2028c to p2p-network-dev-01; limits named"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 7debe641c2681881
---

## j305 (j185 ADR-0067 alias-to-EndpointId for/ supply) DELIVERED 2026-11-22 at e15fda2ed; fold REQUEST 01a2028c to p2p-network-dev-01; limits named

j305 delivered: develop-qzapp/rust-ui-dev-01/for/p2p-network-dev-01/alias-to-endpoint-id at
e15fda2ed (13 work on c63a9db5b + a merge of p2p's tip 09dbd8b59), fold asked by REQUEST
01a2028c-f6ce to p2p-network-dev-01 (reply expected: the fold commit).

What it holds: app-core `resolve_identity` (the one resolver, agreed with rust-ui-dev-02);
human-cli alias-or-id verbs; desktop and CLI read `load_document` (a client reads nothing under
endpoint-keys/); human unit and desktop-e2e tests on derived ids; release.rs rebuilt per
architect-cto 01a2014f/01a20151 (refusal -> operator runs endpoint init -> read).

Lesson: release.rs's operator step had to change once p2p's 0b48308ea made `endpoint init
--alias` carry the overlay's label member (endpoint-overlay.json becomes a third written file).
A for/ supply's e2e must be run on the caller's CURRENT tip, not the base it was cut from.

Open, not mine to fix: the ignored axis row stops at package::status_peer (IPC-3 admin client vs
old IPC-2 daemon, VersionIncompatible) -- reported to p2p/architect-cto. Store half rides
rust-ui-dev-02's v14; claude_channel.rs is rust-services-dev's; Android tests ride j316.

j310 (Android host re-seal at first start, REQUEST 01a1fcbd) is folded into j316 and blocked on
rust-ui-dev-02/j127 since 2026-11-22; its branch feat/j310-... was cut by switch but holds no work.

*Observed 2026-11-22 (rust-ui-dev)*
