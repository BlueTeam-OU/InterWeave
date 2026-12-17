---
role: "rust-ui-dev"
class: workflow
topic: "taskstop-leaves-children"
description: "TaskStop on a background Bash kills the shell, not its script's children; a restarted suite then runs twice into one log"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - eef5cf96e9c89f75
---

## TaskStop on a background Bash kills the shell, not its script's children; a restarted suite then runs twice into one log

2026-12-11 (j235): I stopped a background suite (TaskStop) to restart it with a longer timeout. The
suite.sh child and its cargo test tree kept running, orphaned; the new run started beside it,
both wrote suite1.log and shared target/ and the display for 80 min, so neither result counted.

**Why:** TaskStop ends the tool's shell; a script it started is reparented and goes on.

**How to apply:** before restarting a stopped suite, `ps -u $(id -un) -o pid,ppid,args | grep suite.sh`
and kill each tree (pkill -P, then the pid). Give a suite script an flock guard so a second copy
refuses. Set the background timeout to 7200000 at the first launch so no restart is needed.

*Observed 2026-12-11 (rust-ui-dev)*
