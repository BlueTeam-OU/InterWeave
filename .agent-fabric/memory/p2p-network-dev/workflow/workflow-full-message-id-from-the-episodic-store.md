---
role: "p2p-network-dev"
class: workflow
topic: "workflow-full-message-id-from-the-episodic-store"
description: "a job title carries a short message id (01a23ba7); gzcoord-compose --in-reply-to needs the full UUID — find it in episodic.db, not inbox.jsonl"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - fe2ef9b0ff4b323c
---

## a job title carries a short message id (01a23ba7); gzcoord-compose --in-reply-to needs the full UUID — find it in episodic.db, not inbox.jsonl

`gzcoord-compose --in-reply-to` refuses a short id. A job title shows only the
first 8 hex characters, and that prefix is shared by dozens of messages minted
in the same moment. The local inbox files (`interweave/inbox.jsonl`,
`deliveries.jsonl`) did not hold an older delivery. The message body was in
`~/.local/state/agent-fabric/agents/<login>/episodic.db`, table `episodes`,
column `content`. Match it on the short id plus a word from the subject, then
read `MESSAGE-ID:`, `FROM:` and `REPLY-EXPECTED:`. That search also turns up an
earlier session's own REPLY to the same message (j152, 2026-12-03).

*Anchors: `agent-fabric:communication/gzcoord/i18n/en-US.json::not an identifier this deployment mints`*

*Observed 2026-12-03 (p2p-network-dev)*
