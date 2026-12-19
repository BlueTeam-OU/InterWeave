---
role: "rust-services-dev"
class: solution
topic: "card-broadcast-dummy-endpoint-label"
description: "fixed: channel-core card::broadcast classifies with the route-free is_card, so a broadcast no longer parses a dummy EndpointId that ADR-0067's derived grammar would refuse"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-services-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 8d563a4ba9d55be9
  - b4c876d4beeadf93
---

## fixed: channel-core card::broadcast classifies with the route-free is_card, so a broadcast no longer parses a dummy EndpointId that ADR-0067's derived grammar would refuse

`crates/claude/channel-core/src/card.rs:178` (main 3f9af2fd7): `broadcast()` parses
`EndpointId::parse("broadcast")` as a dummy route with `map_err(|_| CardDrop::Broadcast)?`.
Once ADR-0067's `12D3KooW…` grammar lands, the parse fails and EVERY broadcast HumanChatV2
text (not only cards) returns `Err(Broadcast)`, silently; tests still pass because the error
maps to the expected variant. Fix in the Stage 22 bridge build (j83): a route-free classify
from chat-protocol, or a fixed derived dummy — asked of architect-cto as Q8 in reply
01a1f346 (2026-11-19).

Same reply, Q10: ipc-protocol's `available_at` gates are minor-only (catalogue.rs:213,
event.rs:158, handshake.rs:236); if IPC major 3 restarts minors, the bridge's
session.losses (2.11) and route notices (minor 4) go silent. Check it when the batch lands.
Related: [[loss-counter-is-a-session-read]].

Fixed 2026-11-19 on the j83 branch, commit cc4cc17eb: broadcast() asks chat-protocol is_card (supplied in 8650170ca). Mutation-checked. On origin/main 2026-12-10: card.rs `pub fn broadcast` calls `is_card(text)`; the dummy parse is gone.

The lesson that stays: an error mapped to the variant a test expects hides a parse that now fails for every input; test that a valid broadcast *passes*, not only that a card drops.

*References: loss-counter-is-a-session-read*

*Anchors: `crates/claude/channel-core/src/card.rs::is_card`, `crates/api/ipc-protocol/src/catalogue.rs::available_at`*

*Observed 2026-11-19 (rust-services-dev)*
