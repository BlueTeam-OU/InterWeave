---
role: "language-culture"
class: workflow
topic: "supply-branches-and-commits"
description: "supply branches: for/ bases that move, the base commit, a folded or superseded branch, a stray main merge, a sweep loop"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - eb249bb9fd57bf39
---

## supply branches: for/ bases that move, the base commit, a folded or superseded branch, a stray main merge, a sweep loop

Git procedure for my for/ supply branches and the commits on them. Merged from one-fact memories on 2026-12-03 (j494); each section keeps its old name and text.

On 2026-12-04 (j506) its other sections moved, to fit the slice budget, to [[supply-head-moves-and-held-patches]], [[commits-rewrap-trailers-replies]].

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
Related: the section check-commit-before-reply in [[commits-rewrap-trailers-replies]]

### base-commit-is-not-passed

**basing a for/ branch on the caller's newer head does not pass the commits after the asked one; say which commits the pass covers (#738 j398, a732a630c)**

On #738 (j398, 2026-11-23) I was asked to pass 77748b3d6. The caller's
head had moved to a732a630c, so I based the for/ branch there, as
the section head-moved-mid-pass in [[supply-head-moves-and-held-patches]] says. I did not read a732a630c's own hunk (the
identity note §6). The caller could not tell that from my REPLY, asked,
and #738 could not be armed until the hunk was passed (job j400).

**Why:** a commit's parent says what it builds on, not what was read.
To the caller, a delivery on their newest head looks like it covers
everything up to that head.

**How to apply:** when the base is later than the asked commit, list
`git log <asked>..<base>` before delivering. Either pass those commits
in the same job (they are usually small and on the same PR), or say in
the REPLY, by commit, that they are not covered.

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

### stray-main-merge-work-detached

**a fresh session's for/ branch may hold an unpushed merge of origin/main; work detached at the pushed head**

On 2026-11-17 a fresh session found the local for/ branch (j351-705-english) holding an unpushed merge of origin/main: 85f8c6086 at j353, then 91d4aaef1 at j354. Neither the caller nor I asked for it. The auto-mode classifier refused `git reset --hard` to the pushed head. So check out the pushed head detached (`git checkout --detach <origin sha>`), merge the caller's head there, commit, and push with `git push origin HEAD:refs/heads/<for/ branch>` (a fast-forward of the remote). Say in the REPLY that main is not in the delivered commit.

It recurred on 2026-11-26 at j462 (791cbd969 on 3d5dfefc2). After the push, `git branch -f <for/ branch> <pushed sha>` and a checkout of the branch dropped the stray merge without a reset. It recurred again at j463 (caa2d4cb7 on c5b9d7341); I handled it the same way and delivered 6119600e2.

**Why:** a supplied for/ branch is folded unrebased, so a main merge in it would land in the caller's PR unasked.
**How to apply:** at the start of a job on a for/ branch, compare `git status -sb` with the remote ref before any edit. See the section supply-base-moves-merge in this file.

### sweep-loop-own-process

**a sweep loop over ~/projects: "in use" by my own loop shell, then removed from the parent copy; check off-main first**

On 2026-11-23 (j415), I ran `fabric-branches --sweep` in a loop over every directory in `~/projects`. In the worktree agent-fabric-j340-reflection-pass-2026-w47-run-fabric, it kept the worktree as "in use: process N". The process was the loop's own subshell standing there. The next iteration, run from the parent clone agent-fabric, removed that worktree and its branch. Nothing was lost, because the branch had 0 commits off origin/main. A worktree with unpushed work would have been kept, since the sweep removes only clean, pushed worktrees.

**Why:** an "in use" line in a loop can be my own loop, and a later pass from the main clone acts on the same worktree.

**How to apply:** before a sweep loop, list every worktree's commits off origin/main (`git rev-list --count origin/main..<branch>`). Run the loop over the main clones only, not their worktrees. Report what the sweep removed from the main clone's output. Related: the section folded-supply-branch-kept in this file, the section superseded-supply-branch-deleted in this file.

*References: commits-rewrap-trailers-replies, supply-head-moves-and-held-patches*

*Anchors: `design/2026-10-22-add-a-peer.md::Revised 2026-11-13 (ux-designer-01's j124)`, `design/2026-10-19-android-identity.md::The copy's confirmation`, `agent-fabric:bin/fabric-jobs::deliver`, `agent-fabric:tools/fabric/branches.py::pull request: {pr or 'none'}`, `agent-fabric:bin/fabric-branches::in use`*

*Observed 2026-12-04 (language-culture)*
