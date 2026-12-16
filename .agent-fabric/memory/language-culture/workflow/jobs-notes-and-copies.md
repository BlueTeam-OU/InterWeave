---
role: "language-culture"
class: workflow
topic: "jobs-notes-and-copies"
description: "jobs: read the notes before redoing a job, stand in the job's copy before work, a memory description must parse"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 543362e03e29d697
  - 62cadc963b5fbca5
  - 7171be6ab1534720
  - b9644654d663936f
---

## jobs: read the notes before redoing a job, stand in the job's copy before work, a memory description must parse

How I resume a job: notes before redoing it, its working copy before work, and memory descriptions that parse. Split from [[jobs-messages-and-memory]] on 2026-12-04 (j506) to fit the slice budget; each section keeps its name and text.

### notes-before-redoing-a-job

**read the day's notes for a job before starting it; a held commit may be saved as a patch with a promised next step**

Before working a job, grep the day's notes (`notes/YYYY-MM-DD.md`) for its id. On 2026-11-12, j290 had already been answered in an earlier session. Its REPLY (seq 1052608) promised a branch name and a text, its commit was held back by the one-job-per-session rule, and its edit was saved as `notes/j290-pass.patch`. The new session reworded the paragraph from scratch before finding that record, and then dropped its own variant.

**Why:** a second wording would contradict the text the caller already holds from the earlier reply.

**How to apply:** if the notes hold a saved patch and a promised branch, apply that patch on the named branch and deliver it unchanged. Re-read it only if the tree has moved under it.

The same check applies to a request for work that I may already have delivered. On 2026-11-23, rust-ui-dev-01's REPLY 01a20574 asked for eleven android-identity §9 values. Its REPLY 01a20575 withdrew that a minute later, because j393 (REPLY 01a202b7) had already delivered them. Before queuing such a request, grep every day's notes for the keys. If they were delivered, say so, check that the spec has not moved since the base the values were written on (`git diff <base> origin/main -- <spec>`), and queue nothing.

It worked as written on 2026-11-24, j434 (PR #753 r1 fix): the notes held the findings, the cold read, the commit message and `notes/j434-1bea8ca65.patch`. The caller's branch had not moved, so the fresh session ran `git apply --check`, applied it, ran the line-length and hunk checks of the section rewrap-before-commit in [[commits-rewrap-trailers-replies]], and committed 9627f692a with the saved message. No second pass and no second cold read were needed.

It was missed again on 2026-11-24, in j441. The session-start text said only "start on it", and its last note did not mention the patch. The session edited the paragraph and sent a cold read before it read the notes. The notes held `notes/j441-46683b043.patch`, so the session dropped its own edit, applied the patch and committed it as 65e521ee8. The grep is the first command after reading the job, before any edit or dispatch, whatever the job's last note says. Missed again in j511 (2026-12-04): the redo was pushed before the patch was found, and the patch held a finding the redo lacked. A pushed redo is compared with the patch, finding by finding; what it lacks is a new commit (581aef44d). Related: the section check-commit-before-reply in [[commits-rewrap-trailers-replies]], the section job-copy-before-work in this file.

### job-copy-before-work

**check a job's recorded working copy against its project before working it; a mismatch blocks the commit**

Before starting a job, compare `fabric-jobs show <id>` "project" with "working copy". On 2026-11-10 job j253
(gzapp, a REQUEST for product/i18n/en-US.json) was recorded with the InterWeave worktree; the job-copy guard
(agent-fabric ADR-037 rule 3) refused the commit in ~/projects/gzapp after the copy was finished.

**Why:** a session commits only in its job's copy; the work was done and then had to be carried to another session.

**How to apply:** on a mismatch, settle the job first (a REQUEST that has an amendment queued as its own job:
drop it as superseded and reply), then `fabric-jobs switch` to the job whose copy is right; keep an
unfinished edit as a patch in the notes directory and name it in `fabric-fresh --note`.
When the mismatched job came from a REQUEST and already records a branch (j314, 2026-11-14): `fabric-jobs project`
refuses (branch recorded), `drop` refuses until the REQUEST is answered, and `add --request` refuses a message that
is already a job. What works: compose and validate from a detached scratch worktree of the right clone (reading and
`git worktree add` are allowed), save the patch in the notes directory, `pause` the job with the reason, `add` a
carrier job with `--project`/`--working-copy` naming the right clone and the patch, `switch` to it; the fresh
session commits, sends the REPLY with IN-REPLY-TO the request, then drops the paused job.
If the paused job comes back as active in a later session (j314 did, 2026-11-14, after j315 and j316 were
delivered), check the carrier's commit on origin and its reply, then `fabric-jobs deliver <paused> commit:… branch:…
reply:…` with the carrier's artifacts. Do not redo the work or send a second reply.
Related: [[gzapp-english-holder]].

The guard also covers a second for/ branch inside the same job. On 2026-12-07 (j542) I prepared range 2 in a scratch worktree (`git worktree add <scratchpad>/r2 <head>`), and the guard refused its commit: a path that is outside the copy, or that the guard cannot resolve (a `$W` variable), counts as outside. What worked: `git diff > patch` in the scratch worktree, `git worktree remove`, check out the second for/ branch in the job's copy, `git apply`, commit there. **How to apply:** when a job asks for two for/ branches, do them one after the other in the job's copy, not in parallel worktrees. Never put a scratch path or a variable in a command that commits or pushes.

### memory-description-parses

**A memory description that holds quotes or ": " is one double-quoted YAML string with each inner quote escaped; an anchors: item with an apostrophe is double-quoted too; parse the front matter after writing it**

Seven of my memory files had front matter that did not parse as YAML (j372, fabric-coordinator REQUEST 01a1fae9, PR #735 review F10, 2026-11-21). Six had a description that began and ended with a quote while the quotes inside were not escaped, for example `description: "the list below" in ... say "the focus rules below"`. The seventh had no quotes and held a ": " ("labels.rs: wording ..."). The drain's harvester stripped the outer pair, so the slice heading lost its first and last quote mark.

The same day, j373 (fabric-coordinator REQUEST 01a1fb1e, PR #735 review F15): an unquoted anchors: item with an apostrophe lost it, because the fabric's inline-list reader drops it, and the slice anchor read "Onboardings" and "Js", which match nothing. read-the-cited-section, job-copy-before-work and replaced-predicate-drops-a-claim are now written `anchors: ["...Onboarding's third step"]`.

**Why:** the drain reads the description as YAML and uses it as the slice heading and the index cue. A value that does not parse comes out changed.

**How to apply:** write the description as `description: "<text>"`, with every `"` inside it written `\"`. After writing or editing a memory, run `yaml.safe_load` on the front matter and check that `description` comes back as the text you meant. Write every anchors: item that holds an apostrophe, a quote, a comma or a bracket as a double-quoted string. When a slice already exists, keep the words exactly the same, because the slice heading must not move.


### memory-body-under-budget

**One memory is one claim; the drain splits nothing inside it, so each body stays under 7200 characters (1800 tokens at 4 a character)**

On 2026-12-03 the drain held 7 of my merged topics and listed 8 more as oversized (j506). The drain counts the body after the frontmatter, and a "## section" is not a claim of its own. When a body passes about 6800 characters, split the memory by its sections: the first part keeps the name, and each "in this file" reference is repointed. An anchor value never holds quotes or backticks.

*References: commits-rewrap-trailers-replies, gzapp-english-holder, jobs-messages-and-memory*

*Anchors: `design/2026-10-22-add-a-peer.md::Onboarding's third step`, `agent-fabric:runtime/claude-code/hooks/job-copy-guard.py::outside J's working copy and worktree`, `agent-fabric:memory/README.md::description written as a retrieval cue`*

*Observed 2026-12-07 (language-culture)*
