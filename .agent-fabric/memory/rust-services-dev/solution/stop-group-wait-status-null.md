---
role: "rust-services-dev"
class: solution
topic: "stop-group-wait-status-null"
description: "why spike-001 records hold \"bwrap_wait_status\": null, and where the exit status really is"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-services-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 5ca8533e74537b23
---

## why spike-001 records hold "bwrap_wait_status": null, and where the exit status really is

`stop_group` (spikes/spike-001/s22_org_channels.py) returns `bwrap_wait_status` = the wait status of the pid it was given, which is bwrap only in s22/s27 and Claude Code everywhere else. The field is null whenever the caller reaped that pid before calling: at origin/main 37e348581, 720 recorded shutdowns hold null and 15 hold 0. The Popen drivers (s24 onwards) record the exit themselves as `exit_after_stdin_close`. s23_era.py was the one driver that lost the status. Supply commit ddeda98b4 on develop-qzapp/rust-services-dev-01/for/architect-cto-01/p3-spike-001 records it as `shutdown.claude_wait_status` (job j114, folded by architect-cto-01).

*Anchors: `spikes/spike-001/s22_org_channels.py::bwrap_wait_status`, `spikes/spike-001/s23_era.py::claude_wait_status`*

*Observed 2026-11-21 (rust-services-dev)*
