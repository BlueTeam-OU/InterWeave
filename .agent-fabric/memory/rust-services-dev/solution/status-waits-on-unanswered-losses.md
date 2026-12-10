---
role: "rust-services-dev"
class: solution
topic: "status-waits-on-unanswered-losses"
description: "On IPC 3.0 every bridge status sends session.losses; a fake daemon must answer it or status hangs (no per-call deadline)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-services-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - cff6f653dd4feaee
---

## On IPC 3.0 every bridge status sends session.losses; a fake daemon must answer it or status hangs (no per-call deadline)

On IPC major 3, `session.losses` is available at 3.0, so every `status` tool call of apps/claude-channel sends it. ipc-client (crates/local/ipc-client) puts no deadline on a call, so a scripted daemon that holds the lease and never answers leaves `status` waiting. Under the old 2.1 fakes the read was gated off, so this surfaced only when the fakes moved to IPC_MAJOR (for/bridge-derived-id 3cc3e7879). The fix for a fake is a reader thread that answers each request (`answer_requests` in apps/claude-channel/tests/endpoint_alias.rs). Against a real daemon this is a limit, not a test gap. It was reported to architect-cto for the close, in REPLY 01a20022-daad.

*Observed 2026-11-21 (rust-services-dev)*
