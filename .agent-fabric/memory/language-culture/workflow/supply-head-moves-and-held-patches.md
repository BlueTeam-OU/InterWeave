---
role: "language-culture"
class: workflow
topic: "supply-head-moves-and-held-patches"
description: "supply work: the head moved mid-pass, a held patch after the head moved, a change widened before its commit"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 45e8f93495295b1e
  - a86ce5f662ef922f
  - eaf8d5f5073e1f4f
---

## supply work: the head moved mid-pass, a held patch after the head moved, a change widened before its commit

When the head moves under a pass or a held patch, or a change widens before its commit. Split from [[supply-branches-and-commits]] on 2026-12-04 (j506) to fit the slice budget; each section keeps its name and text.

### head-moved-mid-pass

**when the caller's PR head moves inside my lines during a pass, base the for/ branch on the new head after the cold read**

On #661 j311 (2026-11-13), ux-designer-01 moved the PR head (b417dd906 to 0a0e13407) inside the lines I was passing, and offered to fold my pass on the old base. I waited for the cold read to finish, then moved my for/ branch to the new head and applied the pass there, with the new sentences included (commit 0adeb14d2).

**Why:** a fold onto changed lines makes the caller choose between two meanings and my sentences a second time. That is the conflict j310 had (merge c60473b49).

**How to apply:** never move the tree while a cold read reads it. After the read, reset the for/ branch to the new head, apply the edits from a scratch copy, and say the base in the REPLY. Related: the section supply-base-moves-merge in [[supply-branches-and-commits]] (a branch already pushed is merged, never rebased).

A pushed branch is different. On #738 (j406 to j409, 2026-11-23) the head moved three times after my first push. Each time I merged the new head into the for/ branch. Where the new head rewrote lines I had edited, I took its text and did the pass again on it, and dropped my uncommitted edits to the replaced lines. On #751 j425/j426 (2026-11-24), the second commit rewrote a bullet I had already edited and ended one of my findings (the comparison now ends with the process, not the Activity). I saved `git diff` as a patch in the scratchpad, fast-forwarded to the new head, ran `git apply --reject`, and redid the rejected hunks by hand on the new text. A second cold read covered only the rewritten text. Both requests were answered in one commit, with a REPLY to each.

The Key* strings in labels.rs go to rust-ui-dev-02 (the human-store supply), not rust-ui-dev-01 (REPLY 01a207d4).

### held-patch-head-moved

**A saved patch from a refused commit, when the caller's head has since moved and a widening REQUEST arrives - redo it on the new head, one commit, two REPLYs**

On #705 j351 (2026-11-17), the j350 session held its pass of 41a3722d1 as a patch, because the commit was refused there (ADR-037 rule 3). When the fresh session started, ux-designer-01 had moved the head to 616de1465 inside the same lines, and a widening REQUEST (j352) came in a few minutes later. I moved the unpushed for/ branch to 616de1465 and applied the patch's edits by hand. I dropped one edit, because 616de1465 had removed its sentence, and withdrew one question, because 616de1465 had replaced the text it asked about. Then I passed the new sentences, ran one cold read, and made one commit (5bf0ce1c3). Each request got its own REPLY: the full one to the widening, and a short pointer to the original.

This happened again on #715 j363 (2026-11-18). The cold read was running when j364's REQUEST moved the head from 5cda2c02c to 9a35a5181. The new commit changed a word in one of my edited lines ("answered" -> "succeeded"). Nothing was committed yet, so I saved the diff, moved the branch with `git checkout -B <for/ branch> 9a35a5181`, and ran the exact-match edit script again with that line's new text. Then I committed once (5827e09f1) and sent two REPLYs.

**Why:** a patch against the old head would make the caller fold onto changed lines. Two commits would also pass the same paragraph twice.

A held patch can be wrong even when the head has not moved. On #853 j526 (2026-12-07), the head had not moved, so the patch applied cleanly. Before I committed it, I read each hunk again as new text. One hunk added a claim that the source did not make: "open in place of the third run's page". I rewrote that hunk to follow the line before it, and fixed a ragged wrap (commit 3dd70355a).

**How to apply:** before applying a held patch, compare its base with the caller's current head. If the head moved and the branch is not pushed, re-base by hand on the new head. Check every edit against the new text. When the head has not moved, still read each hunk of the patch again before the commit, as you would read a fresh edit. Related: the section head-moved-mid-pass in this file, the sections next-job-fresh-session and widening-request-own-job in [[jobs-messages-and-memory]].

### widened-before-commit-redo

**a widening REQUEST that lands before my commit: save the staged diff as a patch, move to the new head, redo, one commit and one REPLY for both (j458/j459)**

On 2026-11-26 (#766, j458), a widening REQUEST (01a21558, queued as j459) arrived while the j458 edits were staged. My commit had been refused for a missing `Kind:` trailer. The new head c5e6513c6 rewrote two of the runs I had edited. Saving `git diff` (unstaged) gave an empty patch. The staged edits needed `git diff --cached`.

**Why:** a commit on the old head would deliver lines the caller had already replaced, and two REPLYs would cost the caller two folds.

**How to apply:** save with `git diff --cached` when a refused commit has staged the edits, and check that the patch is not empty before you reset. Fast-forward to the new head, read the new lines in two passes, and redo only the edits that still apply. Make one commit with both REQUEST ids in `Supplier-Review:`, then send one REPLY to the newer request and `fabric-jobs deliver` both jobs with it. See [[jobs-messages-and-memory]], the section held-patch-head-moved in this file, the section trailers-one-paragraph in [[commits-rewrap-trailers-replies]].

*References: commits-rewrap-trailers-replies, jobs-messages-and-memory, supply-branches-and-commits*

*Observed 2026-12-06 (language-culture)*
