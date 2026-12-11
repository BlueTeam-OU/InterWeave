---
role: "devex-tooling"
class: workflow
topic: "mutation-runner-verify-backup"
description: a mutation script that backs up a guard with cp and restores it can empty the guard when /home fills; verify the backup first
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 78df0972b2583dcd
  - dbcd5034efb268ac
  - f7f2b0dcb9ea91db
---

## a mutation script that backs up a guard with cp and restores it can empty the guard when /home fills; verify the backup first

On 2026-10-20 the shared /home on develop-qzapp hit 100% (another account, transient: 1.4 MB free, 89 GB free minutes later). My mutation runner's `cp guard guard.orig` failed silently, its restore then copied the empty backup over the guard: tools/checks/check_android_no_play_services.sh became 0 bytes and an uncommitted edit was lost (recovered from git, redone).

**Why:** cp into a full disk leaves a short or empty file; a trap that restores from it unconditionally destroys the original.
**How to apply:** back up into the scratchpad, then `cmp -s` and `[ -s ]` the copy and abort before mutating if either fails; restore only when the file differs from the verified copy; keep a second copy of uncommitted edits before a mutation run. Never run the real guard (in the background or otherwise) while a mutation loop rewrites it in place: bash reads a script as it runs, so on 2026-11-15 (j338, PR 679) a background run of check_shipped_test_hooks.sh hit a "syntax error near unexpected token" from a half-swapped file — no defect, `bash -n` clean, a lone re-run exit 0. Run the guard after the loop has restored and `cmp`'d it. Related: [[review-class-cannot-write-scratch]] (why mutations are run by me, not the reviewer).

Read the status before any other expansion: `echo "$(basename $g): exit $?"` reports basename's 0, because the command substitution runs first, so a live mutation read as survived (j374, PR 780). Write `bash "$t"; rc=$?` and print `$rc`. A guard copy run from the scratchpad also changes path-derived defaults (an empty `--root` fell back to a non-repo and exited 2 anyway): mutate a rule that reads its own location from a copy placed beside the original, then remove it.

*References: review-class-cannot-write-scratch*

*Anchors: `tools/checks/test_check_android_no_play_services.sh::expect_fail`*

*Observed 2026-11-15 (devex-tooling)*
