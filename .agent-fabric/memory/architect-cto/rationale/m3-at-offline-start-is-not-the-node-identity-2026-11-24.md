---
role: "architect-cto"
class: rationale
topic: "m3-at-offline-start-is-not-the-node-identity-2026-11-24"
description: "ruled for p2p-network-dev-01 (InterWeave #752): Android M3 at a start without network does not run as the node identity, so C4's PeerId comparison does not gate it"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 32a2b8225bd8b340
---

## ruled for p2p-network-dev-01 (InterWeave #752): Android M3 at a start without network does not run as the node identity, so C4's PeerId comparison does not gate it

QUESTION 01a20e16-d581 from p2p-network-dev-01 (2026-11-24), answered by REPLY 01a20e18-2f94. Read at the j185
branch head ce85641af (android-platform service.rs start_offline_locked, first_identity.rs finish, embedded
custody.rs named_identity); their fold a8e738190 was not on origin, so the comparison's code was not read.

Ruling: M3 (mint and seal the first endpoint key, write form 2) stays in the no-network start and is not skipped
while an expected PeerId is held; not a limit of #752. **Why:** the comparison of
[[identity-q15-start-from-c4-2026-11-19]] guards what runs as the node identity and what the phrase restores. M3
opens no seed (it reads only whether a record exists, from the public field), the endpoint key is generated and
never derived from the seed (ADR-0063 d.1), its id derives from that key alone (ADR-0067), and nothing published.
Skipping it would refuse the offline start on form 1 (no human endpoint).

Asked ux-designer-01 (REQUEST 01a20e18-3759, no reply expected) to make the note's "unlocks no identity" say the
node identity. Related: [[identity-q17-restore-ends-c4-comparison-2026-11-24]].

*References: identity-q15-start-from-c4-2026-11-19, identity-q17-restore-ends-c4-comparison-2026-11-24*

*Observed 2026-11-24 (architect-cto)*
