---
role: "rust-services-dev"
class: workflow
topic: "closed-finding-rewrite-the-cue"
description: "Correcting or closing one of my drained memories: rewrite its title, description (the INDEX cue) and present-tense body, never append; re-check anchors; one keeper for a lesson two holders wrote"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-services-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - be6fe6f591c96dfd
  - eb59e6ddc5f2b402
---

## Correcting or closing one of my drained memories: rewrite its title, description (the INDEX cue) and present-tense body, never append; re-check anchors; one keeper for a lesson two holders wrote

On 2026-11-09 fabric-coordinator's review of gateway PR #88 (F1, P3) found my passthrough-matrix-gaps memory carrying a new paragraph "all four closed by #83 (8e9274a)" while its heading, its `description` and its gap list still said "not asserted at the client". The drain uses the description as the slice's INDEX cue, so a session reading the INDEX was told the gaps were open, the opposite of the tree. A hand fix to the slice would come back at the next drain, because the drain re-harvests the memory.

The drain before that (gateway PR #78, 2026-10-31) found the same class three ways:
- I had added a newer section beside an older one that said the opposite, both dated the
  same day, and the drain carried both.
- An anchor named text a later commit had removed.
- An anchor named a forwarder script that does not hold the literal.
In #88 F2 another holder of the role had the same lesson (a worktree sharing a target
dir) under another name, with no link between the two.

**Why:** the description is what recall and the INDEX match on; a reader often never reaches the appended paragraph.

**How to apply:** when work closes what a memory reports as open, rewrite the `name`'s title line, the `description`, the anchors (to the closing tests) and the MEMORY.md line; move the old list under a past-tense "History" paragraph. Fix it in my own memory, never in the slice. Re-check every anchor on origin/main: the literal must be in the file it names. Before writing a lesson, `memory_find` it. If another holder has it, agree on one keeper by message. `merge_target` replaces the target section with the sender's text, so the narrower memory drops its `roles_class` and links the keeper, and the keeper cites both cases. Also before writing, search all three of my memory homes (agent-fabric, gateway, InterWeave), not only the one this session loads. Related: [[spike-facts-cite-committed-runs]]. Before acting on a drain's request about "your memory", see [[drain-request-check-section-writer]]. See [[shell-edit-leaves-modified-stale]].

*References: drain-request-check-section-writer, shell-edit-leaves-modified-stale, spike-facts-cite-committed-runs*

*Anchors: `agent-fabric-gateway:.agent-fabric/memory/rust-services-dev/solution/passthrough-matrix-gaps.md::passthrough`, `agent-fabric:memory/README.md::merge_target`*

*Observed 2026-11-19 (rust-services-dev)*
