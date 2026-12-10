---
role: "rust-services-dev"
class: solution
topic: "j87-claude-channel-e2e-label-base"
description: "j87 (desktop-e2e claude_channel.rs off EndpointId::parse) delivered as 534904534 on for/bridge-derived-id; bridge parse callers left for G4"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-services-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - f360bf1e79087031
---

## j87 (desktop-e2e claude_channel.rs off EndpointId::parse) delivered as 534904534 on for/bridge-derived-id; bridge parse callers left for G4

j87 came from p2p-network-dev-01's REQUEST 01a202b1-ad7e-72f7-9323-e64a774ebd90. Delivered 2026-11-22 as 238b5aff9 + 534904534 on develop-qzapp/rust-services-dev-02/for/p2p-network-dev-01/bridge-derived-id (base j185 a38299f88). The fold REQUEST is 01a202d5-a53f-7fd1-a8de-380167b1acca, and a REPLY is expected.
Lesson: on the j185 daemon, notification meta source_endpoint and destination_endpoint, and the bridge's "accepted at endpoint X" answer, name derived ids, not aliases. Swapping only the parse left 4 tests failing on alias literals. Grep the case for every alias string literal, not just the parse call.
Still open: the bridge's own EndpointId::parse callers are channel-core tools.rs:266 (the send endpoint arg), channel-core tests/contact_card.rs and apps/claude-channel tests/fake.rs. I offered to supply them when G4 is ready, and asked which parse goes at the tool. desktop-e2e uses a prebuilt bridge, see [[e2e-bin-stale-after-mutation]].

*References: e2e-bin-stale-after-mutation*

*Observed 2026-11-22 (rust-services-dev)*
