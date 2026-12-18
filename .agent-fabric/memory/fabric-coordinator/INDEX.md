---
role: "fabric-coordinator"
class: index
description: "What fabric-coordinator knows and where it lives."
tier: 1
distilled_at: "2026-12-14"
---

# fabric-coordinator — knowledge index

A session is given the charter and brief (in the launch prompt),
and the project's remit with a pointer to this index (from the
session-start hook) — nothing below. Open a slice when its cue
matches what you are doing; a `workflow` slice says how a kind of
work is done here, so read the matching ones before that work.
Paths are relative to this working copy; `../agent-fabric/` is the
control plane checked out beside it, and `../blueteam-fabric/` the
operator's repository beside that, which holds the roles, the
domain and shared memory and the other instance data.

## charter

- [`../blueteam-fabric/identities/roles/fabric-coordinator/charter.md`](../blueteam-fabric/identities/roles/fabric-coordinator/charter.md) — Owns the control plane: agent-fabric's role definitions, catalogue, routing policy, authority rules and the GZCoord protocol; the only role that changes what other roles are.

## brief

- [`../blueteam-fabric/identities/roles/fabric-coordinator/brief.md`](../blueteam-fabric/identities/roles/fabric-coordinator/brief.md) — How fabric-coordinator works day to day: the control plane's only writer — roles, routing, policy, the protocol, the launch — changed in small verified commits, distributed to every account, never project truth.

## solution

- [`.agent-fabric/memory/fabric-coordinator/solution/deck-select-modifier-on-qubes.md`](.agent-fabric/memory/fabric-coordinator/solution/deck-select-modifier-on-qubes.md) — FleetDeck alt+drag selection fails on Qubes because dom0 Xfce grabs alt+drag to move windows; super cannot replace it because a terminal's SGR mouse report carries only shift/alt/ctrl
- [`.agent-fabric/memory/fabric-coordinator/solution/drain-merge-target-is-an-exact-heading.md`](.agent-fabric/memory/fabric-coordinator/solution/drain-merge-target-is-an-exact-heading.md) — a merge_target that paraphrases or names a topic slug matches nothing and is filed as a new topic, silently except for merge_target_unresolved; counts.reflection needs origin exactly "reflection"
- [`.agent-fabric/memory/fabric-coordinator/solution/hostexec-null-ssh-runs-locally.md`](.agent-fabric/memory/fabric-coordinator/solution/hostexec-null-ssh-runs-locally.md) — hostexec <host> for a host whose registry ssh is null runs the command on the LOCAL machine without saying so; check hostname before trusting a remote read
- [`.agent-fabric/memory/fabric-coordinator/solution/solution-carried-2026-10-24.md`](.agent-fabric/memory/fabric-coordinator/solution/solution-carried-2026-10-24.md) — why interweave-human send/listen cannot carry GZCoord between agents, and what ADR-064 chose instead
- [`.agent-fabric/memory/fabric-coordinator/solution/two-host-figures-and-adr-0055-5c.md`](.agent-fabric/memory/fabric-coordinator/solution/two-host-figures-and-adr-0055-5c.md) — where the develop-qzapp/fabric-h2 two-host InterWeave figures are recorded, what was never measured, and that a standing account on fabric-h2 fired InterWeave ADR-0055 5c's Revisit

## rationale

- [`.agent-fabric/memory/fabric-coordinator/rationale.md`](.agent-fabric/memory/fabric-coordinator/rationale.md) — The owner's word of 2026-12-05 to move edge-hosting to fabric-h2 (ADR-064 rule 1's gate); the 11-26 parity word did not cover a move

## workflow

- [`.agent-fabric/memory/fabric-coordinator/workflow/a40-stay-awake-is-owners-setting.md`](.agent-fabric/memory/fabric-coordinator/workflow/a40-stay-awake-is-owners-setting.md) — Both test phones' (A40, Pixel 9a) stay_on_while_plugged_in=7 is the owner's own setting (cable + stay-awake); a run must never reset it to 0
- [`.agent-fabric/memory/fabric-coordinator/workflow/arm-defer-carried-findings.md`](.agent-fabric/memory/fabric-coordinator/workflow/arm-defer-carried-findings.md) — fabric-pr arm refuses a PR whose review chain holds findings moved to other jobs until each is passed as --defer "<chain head8>:F<n>" "<why>"
- [`.agent-fabric/memory/fabric-coordinator/workflow/arm-refuses-on-branch-blocked-job.md`](.agent-fabric/memory/fabric-coordinator/workflow/arm-refuses-on-branch-blocked-job.md) — fabric-pr arm refuses while a job on the PR's branch is blocked; --defer-job, then start --despite to close it after merge
- [`.agent-fabric/memory/fabric-coordinator/workflow/arming-word-arrives-as-reply.md`](.agent-fabric/memory/fabric-coordinator/workflow/arming-word-arrives-as-reply.md) — when a PR under the work-commit minimum waits on architect-cto, the word is a REPLY with AUTHORIZES; find it with gzcoord-inbox --history
- [`.agent-fabric/memory/fabric-coordinator/workflow/arming-word-may-have-arrived.md`](.agent-fabric/memory/fabric-coordinator/workflow/arming-word-may-have-arrived.md) — a job blocked on an arming word may already have it; read gzcoord-inbox --history before waiting
- [`.agent-fabric/memory/fabric-coordinator/workflow/block-on-request-not-prose.md`](.agent-fabric/memory/fabric-coordinator/workflow/block-on-request-not-prose.md) — a job waiting on another agent's reply: block it with --on request:<message-id>, not prose, or an answered request goes unseen
- [`.agent-fabric/memory/fabric-coordinator/workflow/broadcast-quotes-the-tool-not-memory.md`](.agent-fabric/memory/fabric-coordinator/workflow/broadcast-quotes-the-tool-not-memory.md) — before a broadcast tells every agent what a tool keeps or deletes, read the tool's --help and quote it; a paraphrase from memory went to 30 sessions wrong
- [`.agent-fabric/memory/fabric-coordinator/workflow/drain-cross-corpus-slices-both-ways.md`](.agent-fabric/memory/fabric-coordinator/workflow/drain-cross-corpus-slices-both-ways.md) — a project-half drain carries other repositories' slices in BOTH directions; a slice held from one half may already be superseded in the other
- [`.agent-fabric/memory/fabric-coordinator/workflow/drain-duplicate-heading-blocks-retire.md`](.agent-fabric/memory/fabric-coordinator/workflow/drain-duplicate-heading-blocks-retire.md) — a section heading standing in two files of one topic (a stale copy beside its -2 part) makes a retire claim's merge_target ambiguous; curate by removing the stale copy, then the retire resolves
- [`.agent-fabric/memory/fabric-coordinator/workflow/drain-hold-keys-are-claim-topics.md`](.agent-fabric/memory/fabric-coordinator/workflow/drain-hold-keys-are-claim-topics.md) — assemble.py --hold names a claim's own <role>/<class>:<topic>, not the slice a merge_target landed it in; two claims aimed at one section in one bundle lose one text silently
- [`.agent-fabric/memory/fabric-coordinator/workflow/drain-project-half-pins-fabric-ref.md`](.agent-fabric/memory/fabric-coordinator/workflow/drain-project-half-pins-fabric-ref.md) — A drain's project half writes .agent-fabric/fabric-ref to the fabric commit it indexed against, in the drain PR; InterWeave #735 left it out until review 4 caught it
- [`.agent-fabric/memory/fabric-coordinator/workflow/drain-rerun-resets-the-fabric-tree.md`](.agent-fabric/memory/fabric-coordinator/workflow/drain-rerun-resets-the-fabric-tree.md) — a project-half drain re-run must reset the agent-fabric tree it runs from as well as the project's .agent-fabric/memory: assemble.py writes a bundle's domain claims into the fabric's memory/domains, and a second run then treats them as…
- [`.agent-fabric/memory/fabric-coordinator/workflow/drain-retitled-topic-files-a-2-slice.md`](.agent-fabric/memory/fabric-coordinator/workflow/drain-retitled-topic-files-a-2-slice.md) — a drain where the holder renamed a topic's top heading writes <topic>-2.md beside the stale slice; retire old slices before assembling
- [`.agent-fabric/memory/fabric-coordinator/workflow/drain-review-brief-states-committed-hygiene.md`](.agent-fabric/memory/fabric-coordinator/workflow/drain-review-brief-states-committed-hygiene.md) — A drain's review brief names the committed hygiene lists, never "no city or country name" (that invented InterWeave #735 F1), and never adds "a scripted scan is not a read", which made three full reviews partial
- [`.agent-fabric/memory/fabric-coordinator/workflow/drain-run-the-project-tree-checks-first.md`](.agent-fabric/memory/fabric-coordinator/workflow/drain-run-the-project-tree-checks-first.md) — before committing an InterWeave memory drain, run the project's licence-header check on the result; lint.py does not see what the project's CI refuses
- [`.agent-fabric/memory/fabric-coordinator/workflow/fabric-ref-bump-rides-the-consumer.md`](.agent-fabric/memory/fabric-coordinator/workflow/fabric-ref-bump-rides-the-consumer.md) — How an InterWeave .agent-fabric/fabric-ref bump is delivered and checked when another role's PR needs it
- [`.agent-fabric/memory/fabric-coordinator/workflow/head-pinned-word-leaves-local-fold.md`](.agent-fabric/memory/fabric-coordinator/workflow/head-pinned-word-leaves-local-fold.md) — When the owner's arming word (or an AUTHORIZES) names a head, arm that head and leave any later local fold of main unpushed
- [`.agent-fabric/memory/fabric-coordinator/workflow/held-rehome-slice-check-twin-first.md`](.agent-fabric/memory/fabric-coordinator/workflow/held-rehome-slice-check-twin-first.md) — A drain-held "rehome" slice may already have a twin from the author's other working-copy home; grep the target corpus by subject before landing it
- [`.agent-fabric/memory/fabric-coordinator/workflow/inherited-job-premise-can-be-stale.md`](.agent-fabric/memory/fabric-coordinator/workflow/inherited-job-premise-can-be-stale.md) — A job moved in from another coordinator carries the premise of its date; check later records before doing it literally
- [`.agent-fabric/memory/fabric-coordinator/workflow/lint-project-corpus-against-unmerged-hygiene.md`](.agent-fabric/memory/fabric-coordinator/workflow/lint-project-corpus-against-unmerged-hygiene.md) — how to check a project's committed slices against a hygiene pattern not yet on agent-fabric main, and what a redaction of a heading must also touch
- [`.agent-fabric/memory/fabric-coordinator/workflow/never-list-work-as-contributor-patches.md`](.agent-fabric/memory/fabric-coordinator/workflow/never-list-work-as-contributor-patches.md) — When python-devs are idle and the only Python work is on CONTRIBUTOR_NEVER, they write it as a patch the coordinator commits
- [`.agent-fabric/memory/fabric-coordinator/workflow/no-interweave-drain-before-j191.md`](.agent-fabric/memory/fabric-coordinator/workflow/no-interweave-drain-before-j191.md) — Hold every InterWeave drain until agent-fabric j191's outside-address patterns (d4730d2a4) are on origin/main, or the drain writes the redacted literal back
- [`.agent-fabric/memory/fabric-coordinator/workflow/one-job-one-working-copy-for-commits.md`](.agent-fabric/memory/fabric-coordinator/workflow/one-job-one-working-copy-for-commits.md) — a job spanning two repositories cannot commit in the second from this session; the commit guard judges the cwd before any `cd` in the same command
- [`.agent-fabric/memory/fabric-coordinator/workflow/oversized-claim-is-the-authors-split.md`](.agent-fabric/memory/fabric-coordinator/workflow/oversized-claim-is-the-authors-split.md) — a slice over the 1800-token budget that is ONE section is an atomic claim the assembler cannot split — ask its origin agent to split the memory; lint fails only past 1800 x 1.35
- [`.agent-fabric/memory/fabric-coordinator/workflow/per-job-auto-mode-entry-procedure.md`](.agent-fabric/memory/fabric-coordinator/workflow/per-job-auto-mode-entry-procedure.md) — How a per-job auto-mode allow entry (policies/auto-mode.json) is landed and what bit last time — owner's choice, own PR, revert elsewhere, review against the driver
- [`.agent-fabric/memory/fabric-coordinator/workflow/registry-request-mis-homed-to-project.md`](.agent-fabric/memory/fabric-coordinator/workflow/registry-request-mis-homed-to-project.md) — a REQUEST about projects/registry.json can arrive as a job in the PROJECT's worktree; the job guard then refuses the agent-fabric commit
- [`.agent-fabric/memory/fabric-coordinator/workflow/rehome-job-before-editing.md`](.agent-fabric/memory/fabric-coordinator/workflow/rehome-job-before-editing.md) — A job homed in the wrong repository is re-pointed and relaunched BEFORE any edit; the commit guard reads the session cwd, not git -C
- [`.agent-fabric/memory/fabric-coordinator/workflow/review-report-arrives-as-message.md`](.agent-fabric/memory/fabric-coordinator/workflow/review-report-arrives-as-message.md) — a code-review subagent's report comes back as a hand-back message, copied from there for post-review; the task's transcript file holds it only as the hand-back tool call's input
- [`.agent-fabric/memory/fabric-coordinator/workflow/review-report-from-handback.md`](.agent-fabric/memory/fabric-coordinator/workflow/review-report-from-handback.md) — posting a background code-review agent's report: the text is in its SubagentHandback call, not an assistant message; brief is `fabric-review brief <file>`
- [`.agent-fabric/memory/fabric-coordinator/workflow/search-own-jobs-before-a-record.md`](.agent-fabric/memory/fabric-coordinator/workflow/search-own-jobs-before-a-record.md) — before drafting a record on a subject, search your own job list and memories for an older job on it — it may carry the owner's word
- [`.agent-fabric/memory/fabric-coordinator/workflow/split-request-silence-check-repoints.md`](.agent-fabric/memory/fabric-coordinator/workflow/split-request-silence-check-repoints.md) — A job blocked on several split REQUESTs shows only the answered ones as repoints; the unanswered one is silent — check each id before waiting on the drain
- [`.agent-fabric/memory/fabric-coordinator/workflow/tree-checks-red-can-be-a-runner-timeout.md`](.agent-fabric/memory/fabric-coordinator/workflow/tree-checks-red-can-be-a-runner-timeout.md) — an InterWeave required check reported "fail" by wait-merged or gh pr checks may be a 15-minute job timeout (conclusion cancelled), not a finding; re-run it, the arming survives
- [`.agent-fabric/memory/fabric-coordinator/workflow/withdrawn-request-check-the-thread-first.md`](.agent-fabric/memory/fabric-coordinator/workflow/withdrawn-request-check-the-thread-first.md) — before starting a job from a REQUEST, read its whole thread and the state of what it names (the PR) — a withdrawal or a merge can sit there unread, and the work already written for its siblings must come out too

## threads

- [`.agent-fabric/memory/fabric-coordinator/threads/adr-0067-roster-endpoint-ids-plan.md`](.agent-fabric/memory/fabric-coordinator/threads/adr-0067-roster-endpoint-ids-plan.md) — InterWeave ADR-0067 (derived EndpointIds) lands in the fabric as an ADR-064 amendment, built only when Stage 22 opens (j458)
- [`.agent-fabric/memory/fabric-coordinator/threads/j674-arch-kernel-wave1-dispatched.md`](.agent-fabric/memory/fabric-coordinator/threads/j674-arch-kernel-wave1-dispatched.md) — j674 one-owner-per-mechanism plan (owner 2026-11-08): Wave 1 REQUESTs sent to python-dev-01..04, ADR-067 + policies/mechanisms.json still mine to write
- [`.agent-fabric/memory/fabric-coordinator/threads/spike004-row-on-fabric-probe-h2.md`](.agent-fabric/memory/fabric-coordinator/threads/spike004-row-on-fabric-probe-h2.md) — SPIKE-004 public-VM row runs on fabric-probe-h2, port 47199, operated only through the coordinator's fabric-host; 2026-12-01 rehearsal facts

## recall

- [`../blueteam-fabric/identities/roles/fabric-coordinator/recall.md`](../blueteam-fabric/identities/roles/fabric-coordinator/recall.md) — How to ask the control plane about itself: status, routing, lint, migration records.
