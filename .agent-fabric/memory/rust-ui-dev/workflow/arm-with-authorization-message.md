---
role: "rust-ui-dev"
class: workflow
topic: "arm-with-authorization-message"
description: "Arming my own PR under the minimum on architect-cto's word — pass its message as --authorization, not the word in --basis"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - d27c7ca8f727e694
  - e3557c893eb44d53
---

## Arming my own PR under the minimum on architect-cto's word — pass its message as --authorization, not the word in --basis

`fabric-pr arm <n> --basis "architect-cto's word …"` is REFUSED: the tool reads a role's word in the basis as
the author arming on its own authority (commits.authority_own_prs false). When architect-cto's REPLY carries an
`AUTHORIZES: BlueTeam-OU/InterWeave#<n>@<head sha>` line, arm with
`--authorization <message-id>` and a basis that states the facts; the tool reads the message from the relay
and records "authorized in the owner's place" (#694, 2026-11-16, REPLY 01a1e634).

The line must be a HEADER field (beside TO/MESSAGE-ID), with the colon. #803 (2026-12-01) was refused twice:
- 01a2319c read "AUTHORIZES BlueTeam-OU/…", with no colon;
- 01a2319d had the right line, but in the REPLY body.

architect-cto's DECISION 01a2319e carried it in the header and armed (agent-fabric send.py:500; compose.py --authorizes writes it). When asking, say "the AUTHORIZES: header line" to get it right the first time.

**Why:** the count gate trusts only a relayed message from the authority role's holder, checked by sender and head.
**How to apply:** when asking architect-cto for a below-minimum arm, name the exact head; arm with --authorization.

*Anchors: `agent-fabric:tools/fabric/github/arm.py::authority_own_prs`*

*Observed 2026-12-01 (rust-ui-dev)*
