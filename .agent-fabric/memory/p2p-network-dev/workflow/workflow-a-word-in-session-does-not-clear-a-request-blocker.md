---
role: "p2p-network-dev"
class: workflow
topic: "workflow-a-word-in-session-does-not-clear-a-request-blocker"
description: "The owner says \"arm N\" while the job waits on a REQUEST for the arming word: fabric-jobs cannot clear it early"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - c3b4ab076f3bffab
---

## The owner says "arm N" while the job waits on a REQUEST for the arming word: fabric-jobs cannot clear it early

A job blocked with --on-request cannot be started before the request has an answer, and once answered it moves on to the addressee's job (job:<login>/jN) until that job ends. A replacement `--on clock:` must lie in the future (UTC, not the owner's local date) and is refused once the time has passed. The hook refuses `fabric-pr arm` while no job is active. Found on #809 on 2026-12-01: the owner's "arm 809" in session could not arm until architect-cto's REPLY carrying AUTHORIZES arrived. `start --despite job:<login>/jN "<why>"` then cleared it, with the REPLY's id as the reason.

**Why:** I set a clock blocker on the owner's local date, which was an hour ahead of UTC, so the job stayed blocked.

**How to apply:** when asking for an arming word, add a line saying an owner's word in session also arms. When the owner gives it, look for the authority's reply first. A blocker is never moved just to get past the tool. See [[workflow-arming-word-from-the-arming-authority-by-message]].

*References: workflow-arming-word-from-the-arming-authority-by-message*

*Anchors: `agent-fabric:tools/fabric/jobsparts/verbs.py::despite`*

*Observed 2026-12-01 (p2p-network-dev)*
