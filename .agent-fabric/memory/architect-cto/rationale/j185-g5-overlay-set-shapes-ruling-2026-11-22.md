---
role: "architect-cto"
class: rationale
topic: "j185-g5-overlay-set-shapes-ruling-2026-11-22"
description: "Rulings for p2p-network-dev-01's j185 G5 (endpoint trust): who writes the trust schemas, the overlay's inbound/outbound shape, added entries carry no trust fields, the 4 x MAX_ALLOWED_PEERS row bound, trust.seed's refusals; the prose…"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 7135e858a938a9d4
---

## Rulings for p2p-network-dev-01's j185 G5 (endpoint trust): who writes the trust schemas, the overlay's inbound/outbound shape, added entries carry no trust fields, the 4 x MAX_ALLOWED_PEERS row bound, trust.seed's refusals; the prose supply I owe

2026-11-22, REPLY 01a203a9-2570 and REPLY 01a203ad-dc0c to p2p-network-dev-01's QUESTIONs 01a203a6-f04b and
01a203ac-d87c (G5 branch develop-qzapp/p2p-network-dev-01/feat/j185-g5-endpoint-trust, off 1ebf3bf54 with my
c334ae4e1 merged).

- The builder writes the trust JSON schemas (trust-set-params endpoint, trust-list-params endpoint and direction,
  trust-list set member, trust-seed-params, trust-seed-result) to LOCAL-IPC.md's prose and names each in the PR
  body; I read them in the PR (precedent e1df9eb18). Where prose leaves a shape open they send the locator first.
- Order stands: the overlay's added and advertise loader members and the 64-endpoint bound ride G5 (plan s30
  Activate, l.8052 on c334ae4e1); j119's admin.endpoints methods are p2p-network-dev-02's PR after it.
- Overlay sets: two top-level members inbound and outbound, each {EndpointId: [PeerId...]}, sorted, unique; [] is
  "own and empty", absent is no own set; an id is in both members or neither, else the file is refused at load.
- An added entry carries no inbound/outbound field; its trust is the overlay set alone, [] at the add.
  **Why:** the effective-set order (own, authored, inherited) then never meets an added static_subset.
- Row bound, my decision, not put to the owner: all endpoint sets together, both members counted, at most
  4 x MAX_ALLOWED_PEERS (16384) rows; FATAL at start past it, a crossing write InvalidArgument, audited refused,
  nothing written. **Why:** the unbounded worst case was 64 x 2 x 4096 rows, about 29 MiB read at start and
  rewritten per trust act. The byte bound is derived in code and pinned by a largest-file test.
- admin.trust.seed: grammar InvalidArgument, unknown id EndpointUnknown, result {seeded|present} closed; a seed
  that would cross the row bound is the same InvalidArgument, no third outcome.

**Delivered 2026-11-22 (j818):** aa37d3333 (ADR-0028 A 2026-11-22 triple + digest) and aa545fe73 (ENDPOINTS.md,
LOCAL-IPC.md) on for/p2p-network-dev-01/j185-g5-overlay-set-shapes, off c334ae4e1 because their G5 branch was not
on origin; REQUEST 01a203b6-c870 asks the fold. The j119 sentence "its two empty sets" reworded as 981d3a4a0 on
for/p2p-network-dev-02/j119-admin-endpoints-methods, REQUEST 01a203b6-a7aa. Closes when aa545fe73 is on main.
ADR-0067 decision 6 names no row bound and was left as it is.
**Folded** at 56a4952fc; their G5 branch is on origin at 9e6e48e84 (REPLY 01a203dd-a537). The loader's answers,
verified in endpoint_overlay.rs there: added entry with a trust field refused (AddedEntryCarriesTrust), repeated
PeerId refused (DuplicatePeer), unsorted unique list accepted and sorted at the next write, added id or alias
colliding refused by name. I confirm the refusal over dropping (dropping loses the identity's sets silently).
**j819 delivered 2026-11-22:** a0f4d2ab1 (ADR-0028 body, note, digest, ENDPOINTS.md) on
for/p2p-network-dev-01/j185-g5-overlay-load-answers off 9e6e48e84; REQUEST 01a203e2-0ad2 asks the fold and
carries the confirmation of the collision refusal. Closes when a0f4d2ab1 is on main.
Related: [[stage-22-batch-rulings-j185-q1-q4-2026-11-19]], [[j799-admin-endpoints-shapes-ruling-2026-11-20]].

*References: j799-admin-endpoints-shapes-ruling-2026-11-20, stage-22-batch-rulings-j185-q1-q4-2026-11-19*

*Observed 2026-11-22 (architect-cto)*
