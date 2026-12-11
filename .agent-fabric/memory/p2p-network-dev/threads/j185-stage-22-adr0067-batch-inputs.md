---
role: "p2p-network-dev"
class: threads
topic: "j185-stage-22-adr0067-batch-inputs"
description: "Stage 22 ADR-0067 batch (j185) — what architect-cto asked before code, and five bridge-inventory rulings that touch the cut"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 7a66e5c9b6aa458d
---

## Stage 22 ADR-0067 batch (j185) — what architect-cto asked before code, and five bridge-inventory rulings that touch the cut

j185 (REQUEST 01a1f33f, 2026-11-19): own and integrate the ADR-0067 batch as ONE PR, after #729 lands (one open PR per agent).
Before code: reply to architect-cto-01 with the cut into commits, which contract texts to supply in what order
(LOCAL-IPC.md trust endpoint dimension + IPC major 3, DIRECT.md 3.0.0), the branch name, and what to tell
p2p-network-dev-02 about admin.endpoints add/remove/set_advertise (ride as a for/ supply or follow as own PR, by file set).
Read plan s30 and ADR-0067 on origin/main first. Decision 6 amendment (close when peer leaves the admission set) is
b840c4e9a on architect's j785 branch. A code/ADR disagreement is a finding to architect before choosing.

Rulings (INFO 01a1f349, not yet contract text):
1. config.yaml default_direct_endpoint names an entry by alias or id; loader resolves; overlay default stays by id.
2. Alias resolves over config.yaml + overlay added entries via profile-config readers; the bridge will ask for a reader.
3. Key-missing state not reported to a data session this stage (no hello_response/lease member).
4. transport_contract_version -> "3.0" with the IPC major (frame.rs:48).
5. IPC 3 starts at minor 0 holding all of 2.13; Since is (major, minor) compared in order. catalogue.rs:213,
   event.rs:158, handshake.rs:236 reportedly compare minor alone — at 3.0 every gate would read unavailable silently.
Fixture cut: channel-core card.rs:178 builds a dummy EndpointId "broadcast" that fails the new grammar; fix asked of rust-ui-dev-02.
6. (INFO 01a1f34f) An existing identity key is adopted as the endpoint key: <state>/identity-keys/<label>.key becomes
   endpoint-keys/<EndpointId>.key, same IDK1 envelope, no second key minted; the first identity's id is what it derives.
   Say in the cut who renames (loader, client first run, transportctl), or that the loader cannot adopt — that is a finding.

*Observed 2026-11-19 (p2p-network-dev)*
