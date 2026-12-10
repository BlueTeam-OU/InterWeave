---
role: "architect-cto"
class: workflow
topic: "owner-word-to-arm-after-a-worked-job-needs-its-own-job"
description: "The owner says \"arm N\" in a session that already worked a job - fabric-pr arm is refused; add a job quoting the word, switch, fabric-fresh"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 8ee4ec6bd9d94690
---

## The owner says "arm N" in a session that already worked a job - fabric-pr arm is refused; add a job quoting the word, switch, fabric-fresh

When the owner gives the word to arm my own PR in a session that has
already worked a job (an arming-word REQUEST answered in place counts),
`fabric-pr arm` is refused by the hook: no job is active and the session
is no longer fresh (agent-fabric ADR-037 rule 3). Met 2026-12-04 with
IW #832 after j971, j972 and j974.

**Why:** a publishing command runs only under an active job, and every
job starts in a fresh session once one has been worked.

**How to apply:** `fabric-jobs add --priority high` a job that quotes the
owner's words, their date, the PR, its counts and the head; `fabric-jobs
switch <id>`; run the `fabric-fresh --job <id>` it prints. The fresh
session arms with the phrase `owner's word` in the basis, after checking
the head has not moved. See [[arming-own-pr-with-its-job-blocked-on-the-word]].

*References: arming-own-pr-with-its-job-blocked-on-the-word*

*Observed 2026-12-04 (architect-cto)*
