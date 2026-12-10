---
role: "rust-services-dev"
class: workflow
topic: "switch-resumes-paused-and-folds-main"
description: "bare fabric-jobs switch takes a paused job before a queued one and merges origin/main into its branch; name the job you want"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-services-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - f115652affa3dac6
---

## bare fabric-jobs switch takes a paused job before a queued one and merges origin/main into its branch; name the job you want

Seen 2026-11-21. I wanted queued j84, but a bare `fabric-jobs switch` (no id) picked paused j83 again
and made it active. It also merged origin/main into j83's branch (reflog: "merge origin/main", commit
699754a2b) without saying so. That merge was unpushed, so `fabric-jobs pause` then refused until the
branch was pushed.

**Why:** a switch run only to look at what comes next actually changes the job list and the branch.

**How to apply:** when a paused job cannot move yet, name the one you want: `fabric-jobs switch <id>`.
If a bare switch has already run, check `git reflog -3` and push before pausing again.

*Observed 2026-11-21 (rust-services-dev)*
