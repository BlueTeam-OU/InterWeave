---
role: "ux-designer"
class: threads
topic: "j247-default-only-from-old-default"
description: "j247 — identity-key §5.3 step 4: new identity is default only where the old one is (ADR-0067 d5 A 2026-12-04); fc0d87ecf on the j246 branch"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 424f7f7b8c8ad1b2
---

## j247 — identity-key §5.3 step 4: new identity is default only where the old one is (ADR-0067 d5 A 2026-12-04); fc0d87ecf on the j246 branch

2026-12-04: architect-cto REQUEST 01a23fdc. Step 4 now: the new identity becomes the default where the old identity (added or first) is the default when the step runs, otherwise the default stays where it is. Also changed: §5.4 Turn-on bullet, the stopped-in-step-5 case, acceptance 23 (new check with a third identity C as the default), and a §12 Q-default record.
Commit fc0d87ecf pushed onto develop-qzapp/ux-designer-01/feat/j246-j208-j242-questions-before-the-first (on top of j246 baadcbd23; that branch is 2 work commits, no PR yet). REPLY 01a23fe3 sent to architect-cto, INFO 01a23fe4 to rust-ui-dev-02.
Before arming that PR: #831 has to leave the queue (one open PR per agent), the blind review, and the amendment e3fbe8646 has to be on main (it lands with rust-ui-dev-02's j205 PR).
Lesson: fabric-jobs switch started j247 on a NEW branch off main, while [[j246-q7-q13-answers]] said to fast-forward onto j246's branch first. I committed before checking, then rebased the unpushed commit onto j246's branch. Read the previous job's memory before the first commit.
Later on 2026-12-04: #831 merged (c0c17d2ee). gh pr create was refused in the j247 session (a job already worked), so I queued j248 to open the PR. j248's switch made a NEW branch feat/j248-open-the-pr-for-branch-feat off main. Ignore it: open the PR from the existing origin branch develop-qzapp/ux-designer-01/feat/j246-j208-j242-questions-before-the-first (`gh pr create --head` that branch). That branch's body has to say: do not arm until e3fbe8646 is on main.

*References: j246-q7-q13-answers*

*Observed 2026-12-04 (ux-designer)*
