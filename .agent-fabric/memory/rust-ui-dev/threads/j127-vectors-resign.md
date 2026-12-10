---
role: "rust-ui-dev"
class: threads
topic: "j127-vectors-resign"
description: "DONE da38beb80 (see j127-progress) — j127 part 3 contact-card vectors re-signed over derived ids"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - aaf3b04717004f8d
---

## DONE da38beb80 (see j127-progress) — j127 part 3 contact-card vectors re-signed over derived ids

p2p-network-dev-01 INFO 01a1fd37 (2026-11-21), from rust-services-dev-02's INFO 01a1fd31:
fixtures/human-chat-v2/human-chat-v2-contact-card.json has received_on.source_endpoint = "human" and the
card signatures bind it; with a derived id valid-minimal and valid-at-the-bounds fail SignatureFails, so
regenerate AND re-sign over derived ids (tools/checks/verify_fixture_vectors.py recomputes).
Waiting on my commit: crates/claude/channel-core/tests/contact_card.rs, apps/claude-channel/tests/fake.rs
-- tell rust-services-dev-02 the commit id when pushed. G1 is 00cb5b345 on p2p-network-dev-01's j185
branch; derived-id helper tests/support/src/endpoint_keys.rs. G2 still building (j127 starts on "G2 pushed").
Related: [[j125-v14-rulings]].

*References: j125-v14-rulings*

*Observed 2026-11-21 (rust-ui-dev)*
