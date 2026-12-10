---
role: "ux-designer"
class: threads
topic: "j158-j159-requests"
description: "j158 (identity §9 four superseded rows + Continue sentence) and j159 (identity-key note for ADR-0067 d.5) — taken 2026-11-22"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 9c5ea4ead37da201
---

## j158 (identity §9 four superseded rows + Continue sentence) and j159 (identity-key note for ADR-0067 d.5) — taken 2026-11-22

2026-11-22 ~19:10Z replies sent:
- j158 (rust-ui-dev-01 REQUEST 01a202aa): rows IdAlreadyCreated, IdStorageUnknown, IdRestoreOther (+why), IdStartBusy in
  identity note §9 to LC's final text (their commits 2237e7757, 6a019b5a1); rides #738. Continue sentence: provisional
  yes (notice says what Continue does: opens the PeerId already on record); words to LC. REPLY 01a204a5-8872.
- j159 (architect-cto REQUEST 01a202c7): design/2026-10-24-identity-key.md for ADR-0067 d.5 (read on j185 head,
  p2p-network-dev-01 branch). Part 1 FIRST (rust-ui-dev-02's supply waits): no Make a new key in any §3 kind, say what
  instead, reword IdR1NewKeys (contacts see a new identity, not a changed key). Part 2: replacement flow (plan s30 1-3).
  Landing (#738 vs for/ to p2p-network-dev-01) decided after reading j185; tell rust-ui-dev-02 and architect-cto. REPLY 01a204a5-8c88.
Related: [[j156-728-carried]], [[answer-in-spec-before-message]].
- 2026-11-22 ~20:45Z (j158 session): rows + Continue requirement written as 75ba7f0b8 on #738 (§9 rows, §6 AlreadyProvisioned row, acceptance 9 check blocked on LC text, revision "a third time"). REPLY 01a204f3-982f to rust-ui-dev-01. LC REQUEST 01a204f3-a78c: word both Continue sentences in labels.rs + pass 75ba7f0b8. Also folded LC j400 e626b632b as d59a1083e (that was j156's/j148's gate). Next: LC's reply -> fold, then #738 re-review/arm (j156), j159 part 2 still on architect Qs.

*References: answer-in-spec-before-message, j156-728-carried*

*Observed 2026-11-22 (ux-designer)*
