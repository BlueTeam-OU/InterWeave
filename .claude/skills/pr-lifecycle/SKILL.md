---
name: pr-lifecycle
description: Taking a change from a fresh branch to a merged PR in the InterWeave repository — the working, integration, opening, landing and follow-up phases, plus concurrent-session and subagent-dispatch rules. Use whenever you start a task in this repository, before the first checkout, reset or commit, and whenever you are about to commit, push, open a PR, arm a merge, or answer review findings. Where a task starts, what a commit contains and why the review rules are what they are stand here too; the arming numbers and the review gate are the repository's git rules (`fabric-git-rules`) and the fleet's `pull-requests` skill.
---

# Landing a change

The repository's git rules are not in `AGENTS.md`: every session is
given them at its start, rendered from the arming policy
(`fabric-git-rules` prints them), and the fleet's `pull-requests` skill
has how a pull request is owned, supplied, counted and armed. Read
both first; where this skill and they disagree, they win, and this skill
is what gets fixed. What stands here is this repository's own: where a
task starts, what a commit contains, the phases as they run against this
tree and its merge queue, and the incidents behind the review rules.

## The phases

**Phase 1 — starting a task**

Which branch the work goes on, and when a branch lands, is the
repository's git rules: one open pull request per agent, the next piece
of work another commit on it while its branch is addable. What follows
is what to check before the first commit.

- Branch name `<hostname -s>/<login>/<type>/<short-desc>`, the login being the agent (`fabric-whoami`), e.g. `develop-qzapp/architect-cto-01/docs/dial-admission-gate`, so every branch traces to its session by host and agent.
- **Check where you are BEFORE the first commit of a new task**, not after a push is rejected. The default state at the start of a task is standing on the *previous* task's branch, which by then is pushed, queued, or merged — and every one of those failure modes is silent.
- Scan for the work before doing the work: `git fetch` and read `origin/main` for the same change already landed or in flight. Adopt or coordinate instead of racing.
- **Check what EVERY open PR touches before choosing this task — other sessions' as well as your own.** `fabric-pr sessions /all /OPEN` lists them; `gh pr view <n> --json files` says what each one holds. Steps 2 and 3 below do not answer this: step 2 asks only about the branch you are standing on, and step 3 sees `origin/main`, where work sitting in an unmerged PR by definition is not. Partition by FILE SET, not by intent: two open PRs touching the same file will conflict, and the second to land pays for it with an unplanned rebase and a re-review of a tree neither review saw. A refactor of a file is a hard exclusion — nothing else may touch that file until it lands. And a task that depends on another being **merged** waits for the merge, not for it to be written; building on an unmerged branch means duplicating its commits or standing on a base nobody reviewed. Whose PR it is changes the RESPONSE, never the check: around your own you re-plan freely, around another session's you partition or coordinate — never push to its branch, rebase it, or answer its reviews. These are start-of-task decisions, which is why they stand in Phase 1.

```
1. git rev-parse --abbrev-ref HEAD            # where am I?
2. gh pr list --head "$BRANCH" --state all    # is this branch spoken for?
3. git fetch && git log origin/main           # has someone already done this?
4. git checkout main && git reset --hard origin/main
5. git checkout -b <host>/<login>/<type>/<short-desc>     # login = fabric-whoami
```

Steps 4–5 are for a session with no open pull request of its own in this repository, or whose branch is no longer addable (the git rules say when). With an addable one open, the work is another commit on that branch: check it out, fetch, and do not cut a second. Where steps 4–5 apply they do not wait on step 2, whose lookup only speaks when a PR already exists.

**Step 4 destroys uncommitted work, and so does any other reset onto
`origin/main`; this is the rule that guards them.** Your starting directory is yours exclusively: assume sole
ownership, and `git add -A`, builds and tests are all trustworthy. If you
observe changes you did not make — a dirty tree at start, foreign edits, or
files you did not create — that is a launcher misconfiguration, two
sessions sharing one checkout. **Stop and report it. Do not reset, do not
stage selectively, do not commit to `main` to get clear of it.** A
`reset --hard` in that state erases another session's uncommitted work, and
nothing afterwards can tell you it happened.

**Phase 2 — working**

```
6.  implement ONE fix / ONE package
7.  add its tests
8.  run the impacted tests
9.  commit (one per root cause, per package)
10. git push
```

Commits are cheap and local, and pushing is ungated — so push whenever the
branch is worth showing, and always before asking for a review, because a
review reads what is on the remote and nothing else.

**Phase 3 — integration**

```
11. git fetch
12. git merge --no-ff origin/main
13. build + test the MERGED tree               ← the step people skip
14. bash tools/checks/scan_semantic_collisions.sh
15. bash tools/checks/check_license_headers.sh
16. git push
```

Step 13 matters because required checks are **not strict**: a branch can
be green against a base it was never built on. Step 14 catches what a
textually-clean merge hides — two sessions minting the same ADR number in
different files, or the same amendment heading. Step 15 catches licence
terms that rode in with copied material.

**Phase 4 — opening**

```
17.  gh pr create --base main --head "$BRANCH"
17a. Agent(code-review, fable, "Review PR <n> …", no isolation)  # THE review of the finished head
17b. fabric-pr post-review <n> <<'EOF' … EOF   # post it at the head; fabric-pr review-status counts it
17c. fabric-pr review-status <n>            # blind reviews against the CURRENT head; unresolved threads
18.  fabric-pr arm <n> --basis "<why>"   # ONLY when done; never `gh pr merge --auto` by hand —
                                #   fabric-pr arm applies the repository's gates before it arms (--help has each): the review
                                #   of the head and no open thread or finding on every PR (architect-cto's --waiver lifts only
                                #   the boundary gate), and under the minimum the owner's word or architect-cto's.
19.  fabric-pr wait-merged <n> &      # background; its exit is the callback
```

**17a is the review, and 17b is what makes it count** — a review that is
not posted at the head is coverage of nothing, and `fabric-pr review-status`
reads the posted object, not the transcript; the `pull-requests` skill has
the rule, and why the session dispatches it is this skill's last section (the
automated reviewer this repository once asked for by comment is retired). **18 sits
below them deliberately**: arming is standing consent, so it belongs after
the gate rather than above it.

Drop `--delete-branch`: the queue owns branch cleanup and `gh` rejects the
flag.

**Phase 5 — landing**: the queue builds the head on current `main`, merges,
and pushes. Return to `main` deliberately, on the notification — never let
a background watcher move your tree.

**Phase 6 — after**

```
20. fabric-pr sessions /unresolved        # what still owes a reply
21. fabric-pr review-status <n>           # was it REALLY reviewed, and against which head
22. fabric-pr reply … <<'EOF'             # reply + resolve one thread; body on STDIN
```

Phase 6 is not optional and nothing reminds you: no red check, no blocked
merge. A PR can and does merge with findings outstanding.

**Answering findings is a TASK, so it starts at Phase 1 like any other** —
fetch, check where you are. The findings arrived on a branch that is
already merged and deleted, so a code fix cannot go there: it is another
commit on your open pull request's branch while that is addable, and
otherwise it is committed on a fresh branch off `origin/main` and opened
when your open one merges. Only the replies go to the old PR.

Never post a reply body through `gh api -f body="…"`: replies quote code,
and a double-quoted body has its backticks command-substituted and its
`$vars` expanded before `gh` sees them. `fabric-pr reply` takes the body on
STDIN for exactly this reason — the same hazard as the heredoc rule for
commit messages.

## Nothing prompts before code lands — the discipline is all there is

`.claude/settings.json` carries an empty `"ask"`. `git push`, `gh pr merge`,
and the GraphQL mutations that do the same job all run without a
confirmation prompt. **This is deliberate**, and it was chosen knowing the
cost: a session idling through review rounds for a human who had already
approved the work spends most of its time waiting.

So read the gates as the whole of the protection, not as a reminder
attached to one.

The chain that lands code is `gh pr merge --auto` → checks → merge queue →
`main`. **Arming is standing consent**: it lands the PR at the first moment
every required check goes green, whether or not anyone is still looking,
and whether or not a review ever arrived. Nothing asks first, nothing
blocks it, and no red check appears afterwards to say it was premature.

What that leaves load-bearing: arm only when the branch is finished, wait
for the review of the current head, and carry zero unresolved P1/P2
findings into a stage closure (`AGENTS.md` §3).

`git push` never landed anything even when it did prompt: `main` is
protected, a pull request is required, and an unarmed PR sits indefinitely.
Push early and often — a review reads what is on the remote and nothing
else.

A session cannot see its own permission prompts, so do not try to infer any
of this from the transcript: an approved action and an auto-allowed one
produce an identical tool result. The only way to know what is gated is to
read `.claude/settings.json`.

## The review, as this repository runs it

The gate itself (a posted blind review of the current head, no open
thread or finding, the work-commit minimum and who may give a word under
it) is the repository's git rules and the fleet's `pull-requests` skill;
`fabric-pr arm --dry-run` prints the numbers. A **security boundary**
here is identity and key handling, trust policy, wire or configuration
parsing, persistence, admission and resource accounting, and anything
cryptographic.

**The review is yours to dispatch — nothing fires on its own.** When the
head is finished, dispatch the review class on it: `subagent_type:
"code-review"`, `model: "fable"`, a description beginning `review` (or
`re-review`), no `isolation` — the dispatch guard denies any other shape.
Brief it with `fabric-review brief`: the repository path, the exact
`base..head`, what must be true and what is out of scope — facts, never
the author's conclusions, because an agent told what the author expects
confirms it. It reads the session tree, which is read-only for it; it may
read widely and report only what the diff causes, each finding quoting
the hunk that causes it, anything pre-existing in a section of its own. Post the review with `fabric-pr post-review
<n>`, a clean one too: the posted object at the head is the coverage,
and a review that lives only in a transcript is one nobody can audit. A
review covers only the head it targets, so a fix range is re-reviewed
before the arm. `fabric-pr review-status <n>` reports it on the `blind
reviews` line against the current head; a marked review counts only from
the PR author's account or a login in `AGENT_FABRIC_REVIEW_POSTERS`, and
one from any other account is listed apart and is not coverage.

One blind review per head is what the gate requires, and there is no
other reviewer to wait for or to summon. A second engine's review of the
head is counted when one is posted and is never required: `codex absent`
in the arm's output is a statement, not a refusal. Anything a bot posts
on its own is a finding to judge, never coverage.

**A finding is judged before it is answered.** Dispatch the class again
with the claim verbatim, the PR number and the repository path; require a
verdict with evidence; reply or fix only after it. A disagreement is
stated with its reasoning, never silently skipped, and a thread is
resolved only when the work it names is done.

**Every review dispatch is standing-authorised on the review class**: the
one on a finished head, the judgement of a finding, a re-review, an audit
of merged code. Do not ask, and do not fall back to a cheaper tier
because a review looks small: a review's failure mode is not a retry, it
is a green PR that merges.

**Arm with `fabric-pr arm <n> --basis "<one line>"`, never by hand.** It
applies every gate of the repository's git rules before it arms, posts the basis as a comment and
prints the watcher line; `--dry-run` says what it would refuse and
`--help` has each gate. Which changed files are a security boundary is
the operator repository's (blueteam-fabric)
`projects/interweave/integration/gh/arm.json`; where a
change touches the subject in a file the paths miss, pass `--boundary`
and propose the path to fabric-coordinator. `--no-boundary "<why>"` lifts
the boundary gate only with `--waiver <message-id>`: architect-cto's
DECISION or REPLY to the arming session carrying `WAIVES:
BlueTeam-OU/InterWeave#<n>@<head sha>` for the current head, asked with
the PR, the head and the reason, never taken on your own reading or on
the owner's word alone.

## Commit shape

**Commit shape and PR shape are different questions.** The multi-fix and multi-package rules here govern COMMITS — one per root cause, one per package. Bisectability, revertability, and reviewability all live at the commit level and are unaffected by batching several commits into one PR.

These rules shape **what a commit contains**. They are not about git hosting, and they apply whether or not the work ends in a PR.

### Multi-fix prompts

When a single prompt asks for **more than one unrelated fix** (different files, different bugs, different ADRs, different concerns — not the natural sub-tasks of one feature), do not bundle them into a single commit. For each fix in turn:

1. implement only that one fix;
2. add or update only the tests directly related to it;
3. run the impacted tests; verify they pass;
4. create one commit scoped to that fix, with a message describing only it;
5. move to the next fix.

A multi-fix prompt produces N commits, not one. Related sub-tasks of the same fix — a change plus its test plus the ADR cross-reference it requires — belong in the same commit; the discriminator is whether they share a single root cause, ADR, or feature.

Do not bundle "while I'm here" cleanups into a fix commit. Note the drift and defer it, or handle it as its own follow-up commit.

### Multi-package prompts

When a single prompt's work spans more than one package under `apps/` or `crates/`, do not bundle it into a single commit even when it is one coherent feature. One commit per package, each with its own tests run before it lands.

Shared contract or documentation edits that enable **one** package's commit may ride with it. Shared edits that enable **more than one** go into their own preceding commit, so each package commit depends on it cleanly. Order by the authority direction: neutral API contracts before the backends and clients that consume them (`AGENTS.md` §4).

### Debugging hygiene

When a bug hunt peels back several independent root causes, each gets its own commit — the multi-fix discriminator is root cause, not symptom. Squashing the chain loses bisectability and the diagnostic narrative.

Clean up before committing: diagnostic instrumentation added during the chase, throw-away fixtures, and commented-out hypotheses. Keep what is genuinely production signal — a warning on a real fallback path, a log on a previously silent swallow. Never push noise "to clean up later".

## Always

- `git fetch` before any push or integrate — your `origin/main` goes stale.
- Orient before EVERY `fetch` / `checkout` / `pull`, not just at task start. Phase 1's five orientation steps cost one command each and are what stop a reflexive `checkout` from moving you off work you had not committed.
- **Never move the tree while async work is in flight.** Background agents and watchers outlive the turn that started them; a `checkout` / `pull` / `reset` underneath them is an unguarded race.
- **Never force-push** unless the user explicitly asks; no history rewrites of published commits.
- Read `git log` before assuming a commit is yours.
- Keep commits coherent and reviewable.
- Preserve repository history when moving files (`git mv` when appropriate).
- Do not mix unrelated architecture changes into implementation commits.
- Do not commit generated build outputs, local runtime state, or secrets.
- Do not publish releases, or change remotes/repository settings, unless explicitly instructed.
- Before committing, inspect the complete staged diff, not only the files you remember editing.

## Repository git configuration

- `origin` is `git@github.com:BlueTeam-OU/InterWeave.git` (a clone whose `origin` still names the former organisation is re-pointed with `git remote set-url origin` before it opens or arms a PR: API writes through the old name fail with HTTP 307); the integration branch is `main`. The repository is **public** — everything committed here is published.
- Commit identity is pinned **repository-locally** (`user.name`, `user.email`), so it does not depend on the machine's global config. Commit and tag signing are likewise pinned local (`user.signingkey`, `commit.gpgsign`, `tag.gpgsign`, `gpg.program`). Do not disable signing per-commit.
- `.gitattributes` pins `* text=auto eol=lf` and marks binary classes, so the index stays canonical across machines. `fixtures/**` is `-text`: frozen vectors are byte-compared, so EOL renormalisation there is a protocol change, not a whitespace one.

## The tooling

The `fabric-pr` verbs are the supported way to observe a PR, run by name.
**Each carries its own `--help`, and that is where the flags, semantics and
exit codes live** — read it rather than trusting a table written
elsewhere, because a table in prose goes stale and `--help` ships with the
command. Their tests live in agent-fabric, with the code.

| command | what it answers |
|---|---|
| `fabric-pr wait-merged <n>` | blocks until the PR reaches a terminal state; run it in the **background**, its exit IS the callback |
| `fabric-pr review-status <n>` | was this PR *actually* reviewed, by whom, and against which head — a head is reviewed when a blind review (the class's, posted with `fabric-pr post-review`) or an independent review targets it |
| `fabric-pr post-review <n>` | post the review class's review as a review object at the head, body on STDIN, marked so the reader counts it |
| `fabric-pr sessions` | which session owns which PR; `/unresolved` lists PRs still owing a reply |
| `fabric-pr reply` | reply to and resolve one review thread, body on STDIN |
| `actions-health.sh` | is Actions healthy enough to be worth spending a run on |

Two things about those exit codes that are easy to misread, and are not
obvious from a single run:

- `BLOCKED` from `fabric-pr wait-merged` while checks are merely pending is the
  normal waiting state, not a verdict.
- `fabric-pr review-status` reports a review of an earlier head as not on head:
  a fix range is re-reviewed before the arm, however small.

## CodeQL alerts on a PR

Code scanning runs on GitHub's default setup and is not a required
context, so a red CodeQL does not stop the queue; its alert is still a
finding, and its thread still counts as unresolved. Judge it like any
other. One shape is settled: `rust/cleartext-logging` on a **uid**,
which this repository prints in refusals on purpose (ADR-0028).

- Source is a **function** (`foo(...)` in the alert text): add a
  `barrierModel` row to
  `.github/codeql/extensions/interweave-rust-models/models/uid.model.yml`,
  under the rule its header states, in your PR.
- Source is a **variable or field** named like a uid (`writes uid`,
  `writes self.owner_uid`): no row can reach it, so the NAME settles
  nothing — trace the VALUE. Dismiss as "false positive" only when it
  is a POSIX account uid (`effective_uid`/`geteuid`, a file owner's from
  `stat`, a peer's from `SO_PEERCRED`, or a parameter carrying one),
  with a comment saying which and citing that file; then resolve the
  thread.

Any other source of that rule — a key, a token, a passphrase, an
application's user identifier — is a real finding until shown
otherwise.

## One open PR, and the two cases for another

**A PR waiting on review does not block the next task, and the next
task is not a second PR.** The repository's git rules allow one open
pull request per agent: while its branch is addable the next piece of
work is another commit on it, and otherwise it is committed locally off
`origin/main` and opened when the merge lands. The two rules that keep
other sessions' work apart from yours — partition by FILE SET rather
than intent, and a task depending on another waits for it to be MERGED —
are start-of-task decisions, in Phase 1 above.

Within one branch, any piece of work, whatever its topic, is another
commit on it, not a second PR. "Different
concerns", "different packages" and "different root causes" are commit
boundaries, satisfied by committing separately. So is "a different small
task": a PR is a review unit, and the arming policy sets a minimum of
work commits before arming without a fresh ask (`fabric-pr arm --dry-run`
prints it) — two small pieces of work ready at the same time are one PR,
not two (the owner, 2026-09-19). A branch at the count the git rules
name is landed and the rest starts a new one after it merges, not a
second PR alongside. The fleet's `pull-requests` skill names the only
two cases for a second one, each said in the new PR: a finding on your
queued PR itself, and a user-visible or CI-blocking fix that must land
now.

**Track what is outstanding.** With several PRs open,
`fabric-pr sessions /unresolved` is the list of what still owes a
reply, and Phase 6 applies to every one of them.

## Dequeuing a PR that is already queued

If a finding lands on a PR that is already queued:

```
gh api graphql -f query='mutation{dequeuePullRequest(input:{id:"<pr node id>"}){mergeQueueEntry{state}}}'
```

`gh pr merge --disable-auto` clears the standing consent but does **not**
dequeue. Confirm `mergeQueueEntry` reads null afterwards, push the fix,
have the new range reviewed, then `fabric-pr arm` again. Pushing to an armed
or queued PR does both for you: `disarm-on-push.yml` takes off an arming
older than the push and any queue entry older than the push or made by
such an arming, then everything present while it runs, and comments on the PR
(agent-fabric ADR-019 §5 rule 5) — when it runs. A lost push webhook, or a
run GitHub refuses at startup (`startup_failure`, as every run was from
2026-12-03 to 2026-12-11 until an Actions event policy allowed its
pull_request_target), leaves the arming on with no comment, so after the
push read `autoMergeRequest` and `mergeQueueEntry` yourself, and look
for the job's comment. Arm again only once the pushed range is
reviewed.

## Concurrent sessions and worktrees

Multiple sessions may work this repository in parallel, possibly on
different hosts. **Isolation is required**, and the model is **one full
`git clone` per session**. Sessions coordinate **only** through `origin`.

- **Your starting directory is yours exclusively**, and the rule for what
  to do when it is not — stop and report, never reset — is in Phase 1
  above, beside the `reset --hard` it guards.
- **Never push to, rebase, or delete a branch another session created.**
  The `<host>/<login>/…` prefix tells you whose it is (older branches carry the clone directory there; the forwarded tools read both). Same for their PRs:
  do not retarget, re-title, or merge them. Only answer review comments on
  PRs you opened — `fabric-pr reply` refuses another session's PR, but the rule
  is yours to keep, not the script's.
- **Never resolve a review thread you have not actually addressed.**
  Resolving signals "this was handled"; a false resolve buries the finding
  with nothing left to catch it.

## Subagent dispatch

**Delegation is the default for every role** (agent-fabric ADR-005 rule
11, 2026-11-12): work over a few lines with a contract goes to a
worktree-isolated class agent in the background and a wide search to
`Explore`, while the session keeps decisions, messages, reviews, short
edits, a chain of dependent steps and the commit of what lands. The
fleet's `subagent-dispatch` skill has that procedure; what follows is
what a dispatch from THIS repository needs. Until that date this skill
said dispatch was opt-in; what remains of that is cost: a wave of agents
on a premium tier is still asked for, not assumed.

**Code review is dispatched without being asked.** Every finished head dispatches the review
class WITHOUT being asked, one per PR — "The review, as this repository runs it" above has the contract,
and this skill's last section for why there is no other
reviewer to wait for: no session context passed, the brief scoped to the PR's
`base..head` range, and the findings posted to the PR and answered
there rather than reported into the transcript — including when there
are none, since a clean review that leaves no comment is
indistinguishable from a review that never happened. The model is
`fable`, the alias the review class rides, by the standing rule below —
not by anything special about this path.

The `PreToolUse` hook matched on `Agent` in `.claude/settings.json` is agent-fabric's
dispatch guard (`runtime/claude-code/hooks/agent-dispatch-guard.sh`, under
`${AGENT_FABRIC_ROOT:-$HOME/projects/agent-fabric}`, or the managed
install's copy where `/etc/claude-code/managed-settings.json` names it). It keys on the
type: a dispatch with no `model` is denied for every type but `fork`
(which continues the session); a coding
class (`code-low`/`-medium`/`-high`/`-plan`) is denied on any alias but
its own and without `isolation: "worktree"`; the read-only harness types
(`Explore`, `Plan`, `claude-code-guide`) are denied WITH isolation — they
cannot write, and a worktree would hide the uncommitted work they are
asked about; and it ASKS, rather than decides, on the premium coding
classes (`code-high`, `code-plan`) and on a premium tier for a type the
class table does not pin. It states why at the moment of the call, so
those rules are not restated here. **The review class is exempt from
both the isolation requirement and the premium-model prompt** — a
review writes nothing, so it reads the session tree with no worktree,
and `fable` is standing for it (agent-fabric ADR-020). That exemption is
narrow on purpose, and a review must be NAMED to get it, all four at
once: `subagent_type: "code-review"`, a description that BEGINS with
`review` or `re-review`, `model: "fable"`, and no `isolation`. Each
condition earns its place — matching `review` anywhere let `Address
review feedback` through, which is a WRITING dispatch that would then
have run with no worktree in the session clone; and without the class
and model conditions a `sonnet` dispatch, or a coding class on `fable`,
could take the exemption and evade the very rules it sits beside.

**Which model, though, is a decision the hook cannot make for you.** It
denies a *missing* `model`, and a coding class on an alias other than its
own; on the premium coding classes, and on `opus` or `fable` for a type
the class table does not pin — a read-only type, or an unclassed one —
it only **asks**, and an ask is
answered by the user, not by the rule. So:

- **`opus` and `fable` are FORBIDDEN as subagent models** unless the user's
  prompt explicitly asks for that tier for that dispatch. "The task looks
  hard" is not authorisation; neither is "the session is already running
  that model" — the hook's own text says the inheritance is the failure
  mode, not the default. **CODE REVIEW IS THE STANDING EXCEPTION** and
  needs no per-dispatch authorisation: every review is a `code-review`
  dispatch on `fable`, the alias the class rides — the one on every
  finished head, one that judges a finding, a re-review, or an audit of
  merged code. The reason: a review's failure mode is not a retry, it is
  a green PR that merges.
- **Choose the cheapest tier that can do the job**: `haiku` for mechanical,
  well-specified work (extraction, pattern-following edits, structured
  search); `sonnet` for judgement work (multi-file reasoning,
  convention-holding prose). NOT reviews — those are `code-review` on
  `fable` by the standing rule above, and this sentence listing them as
  `sonnet` work is what invited a hook exemption wide enough to let a
  `sonnet` review through it.
- **Fan-out multiplies cost by the agent count**, so a large wave is a
  reason to drop a tier, not to keep the session's.

**The hook only speaks when it DENIES.** A compliant dispatch sees nothing
from it, so everything the agent itself must be told has to come from the
prompt you write:

- **The agent stays inside the worktree path it is given, runs no git at
  all, and never commits.** It does not create, enter, exit, or remove a
  worktree. An agent that commits or moves its worktree can make its own
  output uncollectable, or destroy the only copy of it when the session
  performs the force-removal below.

What the hook does not cover either:

- **Both apply inside a `Workflow` script too, and NOTHING ENFORCES THEM
  THERE.** The hook matches the tool name `Agent`, so a workflow's
  `agent(prompt, opts)` calls never reach it, and both fields default the
  wrong way. Write both out on every call:
  `agent(prompt, { model: 'haiku', isolation: 'worktree' })`.
  **The premium-tier rule above is unenforced there in a way it is not for
  a direct `Agent` call**: no ask arrives, so `model: 'opus'` across a wave
  of agents costs what it costs in silence. The rule is the only thing
  standing between a workflow and that bill.
- **`worktree.baseRef` is pinned to `"head"`** in `.claude/settings.json`.
  The default (`fresh`) branches agent worktrees from
  `origin/<default-branch>`, so the agent sees **none** of the unmerged
  task branch — exactly when fan-out is worth doing. Do not revert it, and
  check it before diagnosing a "blind" agent.
- **`head` is the committed HEAD, not your working tree — so COMMIT BEFORE
  YOU FAN OUT.** Uncommitted edits and untracked files are invisible to
  every agent, and an agent asked to extend work you have not committed
  silently reads the *previous* version and reports success against it.
- **Only the session commits.** Collecting an agent's work is a **copy**,
  not a merge: read what it produced, apply it in the clone yourself, and
  commit there. The `worktree-agent-<id>` branch is a by-product of
  isolation, not a delivery mechanism.
- **Partition WRITES by file set, and name that set in each prompt.**
  Isolation made concurrent mutation safe; it did not make it collectable.
  Two agents that both rewrite the same file hand the session two divergent
  versions and no merge. Overlapping reads are free.
- **The harness opens the worktree; the session closes it whenever the
  agent did work.** The harness auto-removes only worktrees left unchanged,
  so every productive dispatch leaves one behind:
  ```
  git worktree list
  git worktree remove --force <path> && git branch -D worktree-agent-<id>
  git worktree prune
  ```
  `.claude/worktrees/` is gitignored because it sits inside the repository
  and each entry holds a `.git` file — without the ignore, `git add -A`
  stages it as an embedded repository and commits a broken gitlink.

## Why the review rules are what they are (the record)

This stood in the instruction file's §9 until 2026-11-19, and the rules
themselves until 2026-12-12, when that section's git text gave way to
the repository's git rules and the fleet's `pull-requests` skill. The
incidents that produced them are here.

- **The gap between a merge and its review is measured in seconds.** PR
  #28 merged at 06:56:03 UTC and the review that found a P1 in it
  arrived at 06:56:15, twelve seconds later, against a branch that no
  longer existed. The finding then cost a fresh branch, a second PR and
  a reply on a merged thread, all to land a two-line fix that would have
  been one more commit had anyone waited.
- **Why the review is the session's to dispatch.** The automated
  reviewer this repository once asked for by comment left heads
  uncovered in three ways and said so in only one. It refused on usage
  limits: #58 and #59 merged with their final heads unreviewed on the
  strength of a refusal that read like an answer (#59 four hours after
  the refusal, carrying a 265-line rewrite of the conformance suite). It
  reviewed an earlier commit, since a push never re-triggered it. And it
  went silent (#72, forty minutes with neither review nor refusal). It
  was retired on 2026-09-25 (agent-fabric ADR-020: the review class is
  the review), with `--automated-only`, the comment ask and the decline
  paths. Its installation may still answer a comment: post none.
- **Why a finding is judged by a second dispatch.** Two findings were
  once dismissed by hand in a row, and both dismissals were wrong.
- **Why the review dispatch is named exactly.** The guard once matched
  `review` anywhere in the description, which let `Address review
  feedback` through: a WRITING dispatch that would have run unisolated
  in the session clone.
- **Why a review needs no worktree.** Isolation keeps an agent's WRITES
  out of the clone and a review writes nothing; `worktree.baseRef` is
  `head`, so a worktree would hide uncommitted work from the one agent
  that must see it.
- **Why the `blind reviews` line is bound to the poster** (agent-fabric
  26d6f98, 2026-09-26). The marker is published in every tree and this
  repository is public, so anyone can post it; a marked review from an
  account that is neither the PR author's nor in
  `AGENT_FABRIC_REVIEW_POSTERS` is reported as `marked, other login`.
- **The words the count rule rests on.** The owner's standing word of
  2026-09-27 ("over 8 commits a PR can be armed without my
  authorization, just complete the job") and of 2026-10-05 ("over 16
  commits don't require my authorization"), ruled on 2026-10-05 to cover
  a boundary PR; under the minimum, then eight, the tool has asked the phrase on every
  PR since agent-fabric #99 (2026-10-06), before which it asked it on
  every boundary PR. The waiver is architect-cto's and never taken alone by
  the owner's ruling of 2026-10-04 (agent-fabric #92); `fabric-pr arm`
  compares its line with the repository `GH_REPO` or, unset, `origin`
  names.
- **Why batches fold.** On 2026-09-19 two PRs of one and four commits,
  both touching the plan, were folded into one: a review costs the same
  for one commit as for ten.
