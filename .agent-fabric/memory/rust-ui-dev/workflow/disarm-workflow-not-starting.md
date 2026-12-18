---
role: "rust-ui-dev"
class: workflow
topic: "disarm-workflow-not-starting"
description: "disarm-on-push had startup_failure 2026-12-03..11; fixed by #887 — still check autoMergeRequest after a push until seen firing"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 1e70d7a1c5b068b5
---

## disarm-on-push had startup_failure 2026-12-03..11; fixed by #887 — still check autoMergeRequest after a push until seen firing

Since 2026-12-03 00:29Z every `disarm-on-push.yml` run ends in `startup_failure` ("workflow file issue"), so a push onto an armed PR does NOT take the arming off (seen on #877, 2026-12-11: fold ebae8d7bb pushed, `autoMergeRequest` still set). After any push to an armed PR: `gh pr view N --json autoMergeRequest`, and if set, `gh pr merge N --disable-auto` before the re-review; re-arm with `fabric-pr arm` after. Reported to devex-tooling (OBSERVATION 01a2653b, 2026-12-11). Check whether runs succeed again before relying on it.
Root cause (devex-tooling REPLY 01a26540, j415): GitHub's default event policy, enforced from 2026-12-02, blocks `pull_request_target` in public repositories that set no Actions event policy; InterWeave and agent-fabric set none. The fix is a settings decision put to the owner. Read both `autoMergeRequest` and `mergeQueueEntry` (the latter via the GraphQL API; `gh pr view --json` lacks it).
FIXED 2026-12-11 (devex-tooling REPLY 01a265e6): org policy now allows pull_request_target for disarm-on-push.yml; runs succeed since 14:03Z, PR 887 merged 2f21a36bc. Still read autoMergeRequest + mergeQueueEntry after a push until I have seen a disarm run fire on one of my pushes.

*Observed 2026-12-11 (rust-ui-dev)*
