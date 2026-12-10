---
role: "p2p-network-dev"
class: workflow
topic: "workflow-review-brief-yaml-lists-are-indented"
description: "fabric-review brief refuses a list item at column 0 (\"not `key: value`\"); indent `  - item`; and wait-merged gives up at 2400s while CI's rust job is still queued"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 93f440d674f4f5d1
---

## fabric-review brief refuses a list item at column 0 ("not `key: value`"); indent `  - item`; and wait-merged gives up at 2400s while CI's rust job is still queued

`fabric-review brief <request.yaml>` (no `render` verb from the PATH wrapper) parses a small YAML subset:
a list under `requirements:` / `scope:` etc. must be indented (`  - item`); a `- item` at column 0
fails with "request line N: not `key: value`" and renders nothing (met on #854, 2026-12-07).

`fabric-pr wait-merged <n>` gives up after 2400 s with exit 4 ("watch expired, state unknown") while
the `rust` check is still pending on a busy host; nothing failed. Re-run it as a background command;
#854 merged on the second watch.

**Why:** both cost a round of confusion on a finished PR.
**How to apply:** indent brief lists; read a wait-merged exit 4 as "still pending", check the PR, re-arm the watch.

*Anchors: `agent-fabric:tools/fabric/review_brief.py::LIST_KEYS`*

*Observed 2026-12-07 (p2p-network-dev)*
