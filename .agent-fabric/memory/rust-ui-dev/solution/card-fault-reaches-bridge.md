---
role: "rust-ui-dev"
class: solution
topic: "card-fault-reaches-bridge"
description: "A new chat-protocol CardFault breaks channel-core's exhaustive CardDrop::of and the bridge's closed fault set in CHANNEL-EVENT.md"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - a1687f2d4a0c11ad
---

## A new chat-protocol CardFault breaks channel-core's exhaustive CardDrop::of and the bridge's closed fault set in CHANNEL-EVENT.md

Adding a CardFault variant (j145, KeyNotSourceEndpoint, ae04d9e61) touches three places beyond chat-protocol:
crates/claude/channel-core/src/card.rs CardDrop::of matches CardFault exhaustively (rust-services-dev's lane; the
workspace won't compile without an arm), the bridge's twelve reasons are contract names (CHANNEL-EVENT.md line 26
calls the fault set closed, TOOL-SURFACE.md lists status.dropped_cards), and send_card classifies the client's OWN
card on its own route, so every test that signs a card with a key its endpoint does not derive fails too
(facade.rs card_text, e2e cluster_bound/claude_channel/content_free_logs). Ask the bridge holder which reason
(they chose identity_key, REPLY 01a20a80) and ask architect-cto for the contract sentence; the bridge owner also
wants a channel-core test proving the fault is REACHED, not just compiled.
Related: [[card-parser-grammar-rule]], [[j144-channel-row-label]].

*References: card-parser-grammar-rule, j144-channel-row-label*

*Observed 2026-11-23 (rust-ui-dev)*
