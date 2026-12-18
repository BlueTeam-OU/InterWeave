---
role: "rust-ui-dev"
class: workflow
topic: "retitle-memory-at-close"
description: "When a thread memory's work closes, rewrite its description to the closing state and name artifacts without home paths — the drain copies both verbatim"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 359b24f636d7a79f
---

## When a thread memory's work closes, rewrite its description to the closing state and name artifacts without home paths — the drain copies both verbatim

A drained slice's heading and INDEX cue come from the source memory's `description:`, so a closing line appended
to the body (DONE, MERGED, RULED) leaves the heading saying "owed / waiting / QUESTION out". The 12-07 drain review
on InterWeave #875 (review on 6cb50b07, F4) flagged eight such headings across rust-ui-dev; fixed at source in j269.
Same review: a home or scratch path is redacted by the drain to "a session scratch path", which loses the fact
(F6), and a city-named time zone is personal detail (F5).

**Why:** a slice fixed by hand on the drain PR is overwritten by the next drain unless the source changes too.

**How to apply:** in the same edit that records a close, rewrite `description:` to lead with the closing state
and its artifact (PR, merge commit). Name an artifact by file name plus "the session's <dir> scratch directory"
or by commit/fingerprint, and say when it is gone; never a `~/` or `/home/` path. Times in UTC (`18:00Z`).
A `[[link]]` names a memory slug, never a skill or a job number. Related: [[merge-target-replaces-whole-section]].

*References: merge-target-replaces-whole-section*

*Anchors: `agent-fabric:policies/hygiene.json::a session's ~/agent-fabric-tmp/ scratchpad`*

*Observed 2026-12-12 (rust-ui-dev)*
