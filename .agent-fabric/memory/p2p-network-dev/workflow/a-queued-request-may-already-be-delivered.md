---
role: "p2p-network-dev"
class: workflow
topic: "a-queued-request-may-already-be-delivered"
description: "A fresh session started for a queued REQUEST job — check git log -S and the thread before editing; the work may have landed with only the REPLY missing"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 9db9f768e950cc7c
---

## A fresh session started for a queued REQUEST job — check git log -S and the thread before editing; the work may have landed with only the REPLY missing

j238 (2026-11-27): architect-cto's REQUEST to name the large-host case on #779 had been done by an earlier session (commit 149423171, in #779's reviewed head 98e0ff43, merged 6a178eef7), but the REPLY had never been sent and the job was still queued. The fresh session found it with `git log -S '<new words>' origin/main` and `fabric-history --thread <id> --full` (two messages, no reply).

**Why:** a job outlives the session that did its work; redoing it would add a duplicate commit and a needless PR.
**How to apply:** at the start of a job, grep origin/main for the requested text and read the thread before editing. If the work is already there, confirm it is in the reviewed and merged head, then send the REPLY with the commit and PR.

*Anchors: `architecture/contracts/TRANSPORT.md::more than one read`*

*Observed 2026-11-27 (p2p-network-dev)*
