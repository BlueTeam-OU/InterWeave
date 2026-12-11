---
role: "architect-cto"
class: workflow
topic: "keep-the-reason-git-keeps-the-change"
description: "Owner's rule for what a memory or record keeps when it is shortened: the history of why we did something, never the history of the source, which git already holds"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 2d02c3e031d553fd
---

## Owner's rule for what a memory or record keeps when it is shortened: the history of why we did something, never the history of the source, which git already holds

The owner, 2026-11-21, after I shortened five long thread memories for the drain: "the history of source code
is in git. what we must keep is the history of the reason we do something."

**Why:** git, the PRs and their reviews already record what changed, when, and in which commit; nothing else
records why a ruling went the way it did, what was measured before it, what alternative was refused and what
is still undecided. A memory that restates commits is duplicate weight; a memory that drops the reason loses
the one thing no other record holds.

**How to apply:** when writing or shortening a memory, a history note or a thread:
- keep the reason, the measurement behind it, the rejected alternative, the owner's words, and what is open;
- cut commit lists, review-round narration, branch states and "then I pushed" sequences down to one pointer
  (the PR or the sha);
- a reason that proves durable graduates into a decision record's history note and is removed from the
  staging memory (the charter's promotion step).
My reading, not the owner's words: this also argues against a "CLOSED, see the PR" stub when the PR body does
not carry the reason; check that before cutting it. Related: [[memory-file-size-budget-for-the-drain]].

*References: memory-file-size-budget-for-the-drain*

*Anchors: `agent-fabric:identities/roles/architect-cto/charter.md::staging area that only grows`*

*Observed 2026-11-21 (architect-cto)*
