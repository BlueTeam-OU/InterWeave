---
role: "p2p-network-dev"
class: workflow
topic: "workflow-a-state-memory-is-a-state-not-a-log"
description: "A job's state memory is rewritten as the current state, not appended to as a run log: the drain takes a file as one atomic claim, and corpus lint fails one past 1800 x 1.35 tokens"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 9a9f0dbe5f70cf29
---

## A job's state memory is rewritten as the current state, not appended to as a run log: the drain takes a file as one atomic claim, and corpus lint fails one past 1800 x 1.35 tokens

The 2026-11-17 drain (InterWeave PR #735) turned my j102, j66 and j69 state memories into single
claims of up to ~2500 tokens. Each had grown by a dated paragraph per session. Corpus lint fails a
claim past 1800 x 1.35 tokens, and the drain cannot split a claim, so fabric-coordinator asked me to
split them (REQUEST 01a1f8fe, job j124, 2026-11-20).

How to apply:
- On each session's update, rewrite the state memory as what is true now (around 250 words or
  fewer). Do not append a timestamped paragraph.
- When the job ends, cut the state memory to its outcome (PR, merge sha, counts, what is carried).
- Move every lesson the log held into its own memory, one fact per file with its own roles_class.
- Check with `wc -w`: about 1300 words is already past the failing token size.

*Observed 2026-11-20 (p2p-network-dev)*
