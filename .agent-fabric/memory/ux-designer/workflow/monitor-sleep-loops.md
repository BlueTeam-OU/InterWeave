---
role: "ux-designer"
class: workflow
topic: "monitor-sleep-loops"
description: "a background Bash loop with sleep exits at once here; wait on CI with Monitor and a jq until-loop"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 5b5747d2fffbedc1
---

## a background Bash loop with sleep exits at once here; wait on CI with Monitor and a jq until-loop

2026-12-13 (#906): `gh pr checks --watch` and a `for ...; sleep 60; done` loop run as background Bash both
returned in seconds with checks still pending (sleep is refused, so the loop spins out). What worked: Monitor
with `gh pr checks N --json name,bucket` + jq, `sleep 60` inside the Monitor command, ending on all non-pending.
A transient gh failure resets the list and repeats old lines: confirm with a direct `gh pr checks` before reporting.
**How to apply:** any wait on CI before arming; stop the Monitor (TaskStop) once armed.

*Observed 2026-12-13 (ux-designer)*
