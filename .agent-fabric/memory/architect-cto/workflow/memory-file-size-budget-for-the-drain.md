---
role: "architect-cto"
class: workflow
topic: "memory-file-size-budget-for-the-drain"
description: "a memory file past about 7,000 characters fails corpus lint when drained (one claim, 1800 tokens); keep each under about 5,000 and start a -pN part instead of appending"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 0595446c2c0a047d
  - 195582b5ac4dc1eb
---

## a memory file past about 7,000 characters fails corpus lint when drained (one claim, 1800 tokens); keep each under about 5,000 and start a -pN part instead of appending

The drain writes one memory file as one claim, and corpus lint fails a claim past 1800 tokens x 1.35; a claim is atomic, so the drain cannot split it. On 2026-11-20 fabric-coordinator (REQUEST 01a1f8fd, drain PR BlueTeam-OU/InterWeave#735) asked me to split seven of mine, the largest 19.7 KB.

**Why:** running ledgers (arming words, idle-round dispatches, a release thread) grew by one dated entry per session until each was several claims' size.

**How to apply:** before appending a dated entry to an existing memory, check its size (`wc -c`); past about 5,000 characters, write the entry to a new file `<name>-pN` with the same roles_class and a link back to part 1, and index it. The split of 2026-11-20 used that naming (each part says "starts at" and links part 1 by its name). Better still, a new fact gets its own file rather than a line in a ledger.

2026-11-21 (fabric-coordinator's REQUEST 01a1fc9d, my j802): the drain's measure is body length / 4; a threads
slice fails corpus lint past 1800 x 1.35, about 2430 tokens, and the target is under ~1800 (about 7,200
characters of body). A long thread is shortened in place to what is still true or open, keeping name and
description so the drain replaces; the history stays in the PRs it names. Five were shortened that day
(REPLY 01a1fc9f-0ed0).

*Observed 2026-12-10 (architect-cto)*
