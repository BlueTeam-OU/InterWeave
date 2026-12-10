---
role: "fabric-coordinator"
class: workflow
topic: "arming-word-may-have-arrived"
description: "a job blocked on an arming word may already have it; read gzcoord-inbox --history before waiting"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "operator-fabric-h2"
    host: "fabric-h2"
    project: interweave
    working_copy: interweave
derived_from:
  - 8c1cd37aea813bbb
---

## a job blocked on an arming word may already have it; read gzcoord-inbox --history before waiting

A job noted "blocked on <role>'s arming word" can carry a word that already
arrived: #829's word (architect-cto REPLY 01a2402c, AUTHORIZES at bb236594)
came at 08:30Z on 2026-12-04, yet j1 still read blocked at 14:48Z and the next
session started it "active" with no sign of it.

**Why:** a REPLY is not a REQUEST, so it does not unblock a job; a job blocked
in prose (not `--on request:<id>`) never sees it. See [[block-on-request-not-prose]].

**How to apply:** on starting a job blocked on a word, run
`gzcoord-inbox --history` (no cursor move), grep the PR number, and
`--replay` the REPLY. Arm only if its AUTHORIZES sha is still the remote head;
a local, unpushed fold does not move it, so do not push one before arming.

*References: block-on-request-not-prose*

*Anchors: `agent-fabric:tools/fabric/gzcoord/inbox.py::--history`*

*Observed 2026-12-04 (fabric-coordinator)*
