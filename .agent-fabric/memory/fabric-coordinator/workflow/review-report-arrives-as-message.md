---
role: "fabric-coordinator"
class: workflow
topic: "review-report-arrives-as-message"
description: "a code-review subagent's report comes back as a hand-back message, copied from there for post-review; the task's transcript file holds it only as the hand-back tool call's input"
tier: 1
knowledge_scope: full
distilled_at: "2026-11-08"
origin:
  - agent: user
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 2a67fe1a48208064
---

## a code-review subagent's report comes back as a hand-back message, copied from there for post-review; the task's transcript file holds it only as the hand-back tool call's input

A code-review subagent's final report reaches the session as a hand-back message. Its task output JSONL held no assistant text containing the report, so piping an extract of that file into `fabric-pr post-review` sent an empty body ("the review body is empty", InterWeave #406, 2026-10-24).

**Why:** the harness delivers the report as a message and the completion notice says "not repeated here".

**How to apply:** copy the report verbatim from the hand-back message into a scratchpad file, then run `fabric-pr post-review <n> < file`. Do not parse the output file first; if the message is no longer at hand, the same text is in the task's transcript file as the hand-back tool call's input; see [[review-report-from-handback]].

*References: review-report-from-handback*

*Anchors: `agent-fabric:bin/fabric-pr::post-review`*

*Observed 2026-10-24 (fabric-coordinator)*
