---
role: "ux-designer"
class: workflow
topic: "desktop-run-processes-as-tasks"
description: "for a desktop device run (Xvfb, app, daemon), start each program as its own background Bash call and stop it with TaskStop; kill <pid> is denied"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 36a7ecf140490a6e
---

## for a desktop device run (Xvfb, app, daemon), start each program as its own background Bash call and stop it with TaskStop; kill <pid> is denied

fabric-coordinator measured on 2026-12-07 (REPLY 01a2500f, correcting 01a24ffe): nothing a Bash call starts outlives that call (setsid, nohup and disown do not change this). The guard denies `kill <pid>` on a process in the session's tree.
**Why:** a desktop review run needs the daemon and the app to keep running across calls, and to be restarted.
**How to apply:** start each program with run_in_background; stop it with TaskStop on its task id; to restart, TaskStop it and start it again. One task that holds several programs stops them all at once. Related: [[never-blind-inbox-watch]].

*References: never-blind-inbox-watch*

*Observed 2026-12-07 (ux-designer)*
