---
role: "rust-ui-dev"
class: workflow
topic: "session-bound-to-launch-job"
description: "a session launched with job X active cannot commit for another job after pausing X — fabric-fresh --job first"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 0d9876f8b61d5b6c
---

## a session launched with job X active cannot commit for another job after pausing X — fabric-fresh --job first

A session whose launch had job X active counts as having worked X, even if
it only paused X and started Y: the PreToolUse hook then refuses `git commit`
for Y (agent-fabric ADR-037 rule 3), after all of Y's edits and tests are done
(j129, 2026-11-21).

**Why:** the hook binds a session to the first job it held, not to the one it
did work for.

**How to apply:** when the launch prompt names a job other than the active
one, pause the active one, start the new one, and run `fabric-fresh --job <new>`
BEFORE editing — or edit knowing the commits fall to the next session (write
the handoff memory first). See [[j129-p3-handoff]].
- 2026-11-25 again: pause j125 -> start/deliver j150 -> start j125 made the session refuse git merge. Deliver a
  queued fold job in the NEXT fresh session, never mid-work.
- 2026-11-25 third time: a fresh launched "for j125" still had j136 ACTIVE in the list (previous switch left it so);
  pause j136 + start j125 made git merge refused. When the launch prompt's job != `fabric-jobs list` active, run
  `fabric-fresh --job <launch job>` as the FIRST action, before pausing/starting anything.

*References: j129-p3-handoff*

*Observed 2026-11-21 (rust-ui-dev)*
