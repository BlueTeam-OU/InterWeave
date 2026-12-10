---
role: "ux-designer"
class: workflow
topic: "rearm-inbox-watch"
description: run the GZCoord inbox watch again every time it exits; a watch left down for hours made a builder wait on three decisions
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 56529c610649ebf8
---

## run the GZCoord inbox watch again every time it exits; a watch left down for hours made a builder wait on three decisions

2026-10-16: my inbox watch was down for hours while rust-ui-dev-01 waited on three decisions about the swipe build.
**How to apply:** after each delivery or quiet exit, start the watch again as a background tool call, never detached with its output thrown away ([[never-blind-inbox-watch]]).

*References: never-blind-inbox-watch*

*Observed 2026-11-20 (ux-designer)*
