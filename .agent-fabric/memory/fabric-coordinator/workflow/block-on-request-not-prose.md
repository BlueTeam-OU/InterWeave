---
role: "fabric-coordinator"
class: workflow
topic: "block-on-request-not-prose"
description: "a job waiting on another agent's reply: block it with --on request:<message-id>, not prose, or an answered request goes unseen"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "operator-fabric-h2"
    host: "fabric-h2"
    project: interweave
    working_copy: interweave
derived_from:
  - 5bd0341ee22634f4
  - dc9caa7a158dc8f5
---

## a job waiting on another agent's reply: block it with --on request:<message-id>, not prose, or an answered request goes unseen

Block a job that waits on another agent's answer with a checkable blocker: `fabric-jobs block <job> "<note>" --on request:<MESSAGE-ID>`, or `job:<login>/j<n>` once the other agent has queued the work. Do not use only a prose "blocked on" note.

**Why:** On 2026-12-04 the job record for j1 (InterWeave #829) said in prose that it was blocked on language-culture-en's F10/F11. Their REPLY arrived at 05:45. A later session still ended at 07:01 treating j1 as blocked. The next session ran `fabric-jobs block j1 ... --on request:01a23f91-...`, and the tool printed "blocker cleared" at once. That is how the reply was found.

**How to apply:** When a REQUEST goes out, block on its message id at once. When the other agent's REPLY only says "undertaken", block on their job (`job:<login>/j<n>`). A `request:` blocker clears on any reply, including "undertaken", so it does not track the delivery.

Never block a job on `pr:` for its own PR when the job still has to arm that PR. `block` only adds blockers, `start` refuses while any blocker is pending, and `pause` takes only active jobs. The job then cannot become active again to arm, and the PR cannot merge without the arm. This happened on 2026-12-12 with j74 and InterWeave #892. The way out was a new job for the arm (j221); the tool defect is j222. A `request:` blocker also resolves to the sender's own job (`job:<login>/j<n>`) once their reply is queued.

*Anchors: `agent-fabric:tools/fabric/jobsparts/blockers.py::REQUEST = re.compile`*

*Observed 2026-12-11 (fabric-coordinator)*
