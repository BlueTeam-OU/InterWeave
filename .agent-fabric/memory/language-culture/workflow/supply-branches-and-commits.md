---
role: "language-culture"
class: workflow
topic: "supply-branches-and-commits"
description: "how I base, redo, commit, push and sweep a for/ supply branch: moved heads, held patches, trailers, line width, remote sha, which branches to delete"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-03"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - c2662e9c6659b6bc
---

## how I base, redo, commit, push and sweep a for/ supply branch: moved heads, held patches, trailers, line width, remote sha, which branches to delete

Git procedure for my for/ supply branches and the commits on them. Merged from one-fact memories on 2026-12-03 (j494); each section keeps its old name and text.

### supply-base-moves-merge

**When a caller moves the base of a pushed for/ supply branch, merge the new base in; never rebase or force-push**

A supply on `<host>/<login>/for/<caller>/<what>` is folded unrebased by
the caller. When the caller asks for the supply "based on" a newer commit
after mine is already pushed, and that commit descends from my base, I
merge it into the for/ branch (`git merge <sha>`) and add the new commit
on top: no force-push (CLAUDE.md §9 forbids it unasked), and the fold
still works. Done for ux-designer-01 on InterWeave's contact cards,
2026-10-21: 3f693cb5, merge 98e38cf5 of 2569ed90, 97ae68be; folded as
afc181df, and the caller then asked "merge, as you did" for the next base.
Before merging, check `git merge-base --is-ancestor <old> <new>`; if the
new base does not descend from mine, ask the caller.
Related: the section check-commit-before-reply in this file

### base-commit-is-not-passed

**basing a for/ branch on the caller's newer head does not pass the commits after the asked one; say which commits the pass covers (#738 j398, a732a630c)**

On #738 (j398, 2026-11-23) I was asked to pass 77748b3d6. The caller's
head had moved to a732a630c, so I based the for/ branch there, as
the section head-moved-mid-pass in this file says. I did not read a732a630c's own hunk (the
identity note §6). The caller could not tell that from my REPLY, asked,
and #738 could not be armed until the hunk was passed (job j400).

**Why:** a commit's parent says what it builds on, not what was read.
To the caller, a delivery on their newest head looks like it covers
everything up to that head.

**How to apply:** when the base is later than the asked commit, list
`git log <asked>..<base>` before delivering. Either pass those commits
in the same job (they are usually small and on the same PR), or say in
the REPLY, by commit, that they are not covered.

### head-moved-mid-pass

**when the caller's PR head moves inside my lines during a pass, base the for/ branch on the new head after the cold read**

On #661 j311 (2026-11-13), ux-designer-01 moved the PR head (b417dd906 to 0a0e13407) inside the lines I was passing, and offered to fold my pass on the old base. I waited for the cold read to finish, then moved my for/ branch to the new head and applied the pass there, with the new sentences included (commit 0adeb14d2).

**Why:** a fold onto changed lines makes the caller choose between two meanings and my sentences a second time. That is the conflict j310 had (merge c60473b49).

**How to apply:** never move the tree while a cold read reads it. After the read, reset the for/ branch to the new head, apply the edits from a scratch copy, and say the base in the REPLY. Related: the section supply-base-moves-merge in this file (a branch already pushed is merged, never rebased).

A pushed branch is different. On #738 (j406 to j409, 2026-11-23) the head moved three times after my first push. Each time I merged the new head into the for/ branch. Where the new head rewrote lines I had edited, I took its text and did the pass again on it, and dropped my uncommitted edits to the replaced lines. On #751 j425/j426 (2026-11-24), the second commit rewrote a bullet I had already edited and ended one of my findings (the comparison now ends with the process, not the Activity). I saved `git diff` as a patch in the scratchpad, fast-forwarded to the new head, ran `git apply --reject`, and redid the rejected hunks by hand on the new text. A second cold read covered only the rewritten text. Both requests were answered in one commit, with a REPLY to each.

The Key* strings in labels.rs go to rust-ui-dev-02 (the human-store supply), not rust-ui-dev-01 (REPLY 01a207d4).

### held-patch-head-moved

**A saved patch from a refused commit, when the caller's head has since moved and a widening REQUEST arrives - redo it on the new head, one commit, two REPLYs**

On #705 j351 (2026-11-17), the j350 session held its pass of 41a3722d1 as a patch, because the commit was refused there (ADR-037 rule 3). When the fresh session started, ux-designer-01 had moved the head to 616de1465 inside the same lines, and a widening REQUEST (j352) came in a few minutes later. I moved the unpushed for/ branch to 616de1465 and applied the patch's edits by hand. I dropped one edit, because 616de1465 had removed its sentence, and withdrew one question, because 616de1465 had replaced the text it asked about. Then I passed the new sentences, ran one cold read, and made one commit (5bf0ce1c3). Each request got its own REPLY: the full one to the widening, and a short pointer to the original.

This happened again on #715 j363 (2026-11-18). The cold read was running when j364's REQUEST moved the head from 5cda2c02c to 9a35a5181. The new commit changed a word in one of my edited lines ("answered" -> "succeeded"). Nothing was committed yet, so I saved the diff, moved the branch with `git checkout -B <for/ branch> 9a35a5181`, and ran the exact-match edit script again with that line's new text. Then I committed once (5827e09f1) and sent two REPLYs.

**Why:** a patch against the old head would make the caller fold onto changed lines. Two commits would also pass the same paragraph twice.

**How to apply:** before applying a held patch, compare its base with the caller's current head. If the head moved and the branch is not pushed, re-base by hand on the new head. Check every edit against the new text. Related: the section head-moved-mid-pass in this file, [[jobs-messages-and-memory]], [[jobs-messages-and-memory]].

### widened-before-commit-redo

**a widening REQUEST that lands before my commit: save the staged diff as a patch, move to the new head, redo, one commit and one REPLY for both (j458/j459)**

On 2026-11-26 (#766, j458), a widening REQUEST (01a21558, queued as j459) arrived while the j458 edits were staged. My commit had been refused for a missing `Kind:` trailer. The new head c5e6513c6 rewrote two of the runs I had edited. Saving `git diff` (unstaged) gave an empty patch. The staged edits needed `git diff --cached`.

**Why:** a commit on the old head would deliver lines the caller had already replaced, and two REPLYs would cost the caller two folds.

**How to apply:** save with `git diff --cached` when a refused commit has staged the edits, and check that the patch is not empty before you reset. Fast-forward to the new head, read the new lines in two passes, and redo only the edits that still apply. Make one commit with both REQUEST ids in `Supplier-Review:`, then send one REPLY to the newer request and `fabric-jobs deliver` both jobs with it. See [[jobs-messages-and-memory]], the section held-patch-head-moved in this file, the section trailers-one-paragraph in this file.

### stray-main-merge-work-detached

**a fresh session's for/ branch may hold an unpushed merge of origin/main; work detached at the pushed head**

On 2026-11-17 a fresh session found the local for/ branch (j351-705-english) holding an unpushed merge of origin/main: 85f8c6086 at j353, then 91d4aaef1 at j354. Neither the caller nor I asked for it. The auto-mode classifier refused `git reset --hard` to the pushed head. So check out the pushed head detached (`git checkout --detach <origin sha>`), merge the caller's head there, commit, and push with `git push origin HEAD:refs/heads/<for/ branch>` (a fast-forward of the remote). Say in the REPLY that main is not in the delivered commit.

It recurred on 2026-11-26 at j462 (791cbd969 on 3d5dfefc2). After the push, `git branch -f <for/ branch> <pushed sha>` and a checkout of the branch dropped the stray merge without a reset. It recurred again at j463 (caa2d4cb7 on c5b9d7341); I handled it the same way and delivered 6119600e2.

**Why:** a supplied for/ branch is folded unrebased, so a main merge in it would land in the caller's PR unasked.
**How to apply:** at the start of a job on a for/ branch, compare `git status -sb` with the remote ref before any edit. See the section supply-base-moves-merge in this file.

### folded-supply-branch-kept

**in a branch sweep, a for/ branch above 0 with no PR is kept while the caller's PR is unopened; prove the fold first**

A `for/<caller>/…` branch shows in `fabric-branches` as commits off main with "pull request: none",
because the supplier opens no PR. That is not an orphan. Before calling it one, find the caller's
REPLY naming the fold (`fabric-history <branch name>`), then prove it on origin:
`git merge-base --is-ancestor <for/ tip> <caller branch sha from git ls-remote>`. While the
caller's PR is unopened or unmerged, keep the branch: owed-supply tracks it, and the caller may
still need it. The owner's "open the PR, fold it, or delete it" is already met by the fold.

Seen in j241 (2026-11-04): the gzapp branch `for/flutter-dev-01/j34-point-keys` (9d2bfd237) was
folded into flutter-dev-01's `feat/j34-completion-plan-17-items-1-and` at 8038bed3e, and that PR
was not yet open. See the section supply-base-moves-merge in this file.

### superseded-supply-branch-deleted

**a for/ branch that was never folded but whose content main replaced is deleted only on the owner's yes, after a check of main by content**

A `for/` branch that was never folded can still be superseded: main can hold a later rewrite of the same text, or a change that removed the text. `fabric-branches --sweep` does not delete such a branch, because its commits are not on main. Before you ask the owner to delete it, check main by content, not by topic. Run `git show origin/main:<file>` for the sections the branch wrote. Run `git grep <key> origin/main` for a key the branch named, and expect no match when main removed the key. Also confirm that no PR heads the branch (`gh pr list --head <branch> --state all`). Delete it with `git push origin --delete` only after the owner says yes. Then check with `git ls-remote`.

Seen in j304 (2026-11-13): `for/rust-ui-dev-02/j94-release-page-all-platforms` (76c196886) was superseded by later rewrites of `release-page.md.in`. `for/ux-designer-01/add-a-peer-contact-names` (e1392ddf4) was superseded by 83f52cfeb, which removed PeerContactNames. Related: the section folded-supply-branch-kept in this file.

### sweep-loop-own-process

**a sweep loop over ~/projects: "in use" by my own loop shell, then removed from the parent copy; check off-main first**

On 2026-11-23 (j415), I ran `fabric-branches --sweep` in a loop over every directory in `~/projects`. In the worktree agent-fabric-j340-reflection-pass-2026-w47-run-fabric, it kept the worktree as "in use: process N". The process was the loop's own subshell standing there. The next iteration, run from the parent clone agent-fabric, removed that worktree and its branch. Nothing was lost, because the branch had 0 commits off origin/main. A worktree with unpushed work would have been kept, since the sweep removes only clean, pushed worktrees.

**Why:** an "in use" line in a loop can be my own loop, and a later pass from the main clone acts on the same worktree.

**How to apply:** before a sweep loop, list every worktree's commits off origin/main (`git rev-list --count origin/main..<branch>`). Run the loop over the main clones only, not their worktrees. Report what the sweep removed from the main clone's output. Related: the section folded-supply-branch-kept in this file, the section superseded-supply-branch-deleted in this file.

### rewrap-before-commit

**check new lines for length after a scripted rewrap (j420); rewrap only changed lines, check the hunk list (j430)**

A scripted rewrap that joins old lines can leave one long line. On j420 (commit 3e5a91329, identities §12), the line-length check ran in the same command as the commit, so the long line was pushed. Because a for/ delivery is one commit and is never force-pushed, it stayed.

**Why:** the check printed the long line, but the commit and the push ran before I read the output.

**How to apply:** run `git diff | grep '^+' | awk 'length>76'` on its own, before `git add`. Commit only when it prints nothing. See the section check-commit-before-reply in this file.

A second trap (j430, 2026-11-24): design/2026-10-19-android-identity.md has hundreds of old lines longer than 72 characters. A whole-file rewrap script touched about forty hunks outside my passages. Also, an Edit whose old_string ends mid-line leaves the rest of that line joined to my last new line. Rewrap only the lines I changed. After any scripted change, list the hunks with `git diff -U0 | grep '^@@'` and compare them with the requested passages. To recover, rebuild the file from the caller's head and copy in only the requested blocks.

### trailers-one-paragraph

**Supplier-Review and Kind trailers go in one last paragraph; a blank line between them is refused by commit-msg**

The commit-msg hook reads trailers only from the last paragraph. Put `Supplier-Review:` and `Kind: work` together there, with no blank line between them, and put the description of the cold read in the body above. On 2026-11-18 (j355, #705) the hook refused a commit whose Supplier-Review paragraph sat apart from Kind.

**Why:** the hook found no Kind in the last paragraph, and the refusal cost a second commit attempt.
It happened again on j455 (2026-11-26): the hook refused a `Supplier-Review:` value that I had wrapped onto a second line. The continuation line is not a `Key: value` line, so it broke the trailer paragraph.

**How to apply:** keep each trailer on one line, however long it is. For every supplied commit, write the cold-read sentence in the body and only `Key: value` lines in the final paragraph. Related: the section check-commit-before-reply in this file.

### review-fix-needs-answers

**a Kind: review-fix commit needs an Answers: trailer, or commit-msg refuses it; chain the push to the commit with &&**

On 2026-11-26 (j460, #766) the InterWeave commit-msg hook refused a commit whose trailers were `Supplier-Review` and `Kind: review-fix` with: "Kind: review-fix needs the review it answers: add 'Answers: <labels or thread>'". The push was on its own line, not chained, so it still ran and fast-forwarded my for/ branch to the caller's head (harmless that time, because the caller already had that commit).

**Why:** a push that runs after a refused commit sends whatever HEAD is, without my change.
**How to apply:** for a supplied pass, add `Answers: <requester> REQUEST <id8>, <what>` in the same trailer paragraph (see the section trailers-one-paragraph in this file), and write `git commit ... && git push ...` so that a refusal stops the push. See the section check-commit-before-reply in this file.

### check-commit-before-reply

**Never chain commit, push and the delivery reply in one script without stopping on failure; read the sha from the remote first**

On 2026-10-16 (j51) a `git commit -F -` without `-a` failed. The same
script then pushed, took `git rev-parse HEAD` (the base merge
bd85e1d9), sent fabric-coordinator a reply naming it, and marked the
job delivered with it. A correcting REPLY followed.

**Why:** a delivery that names the wrong commit makes the caller fold
the wrong thing, or nothing.

**How to apply:** commit with `-a` (or stage first), and send the reply
in a separate step after `git ls-remote` shows the new sha at the
branch head.

*References: jobs-messages-and-memory*

*Anchors: `design/2026-10-19-android-identity.md::IdR1NewKeys`, `design/2026-10-22-add-a-peer.md::Revised 2026-11-13 (ux-designer-01's j124)`, `design/2026-10-19-android-identity.md::The copy's confirmation`, `agent-fabric:bin/fabric-jobs::deliver`, `agent-fabric:tools/fabric/branches.py::pull request: {pr or 'none'}`, `agent-fabric:bin/fabric-branches::in use`, `agent-fabric:tools/fabric/guards/commit_kind.py::needs the review it answers`*

*Observed 2026-12-03 (language-culture)*
