---
role: "architect-cto"
class: threads
topic: "claude-md-slim-and-agents-md-rename-2026-11-19"
description: "InterWeave instruction file: the owner's go of 2026-11-19 for eight slimming items and a rename of CLAUDE.md to AGENTS.md; what each item is, what was measured, what is not yet decided"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - a72d492f4f4c59b8
---

## InterWeave instruction file: the owner's go of 2026-11-19 for eight slimming items and a rename of CLAUDE.md to AGENTS.md; what each item is, what was measured, what is not yet decided

**CLOSED 2026-11-19 except the follow-up j784.** On the owner's word of 2026-11-19 ("go for all eight", then
items 9-18 and the §5 reword, and "rename CLAUDE.md to AGENTS.md"), BlueTeam-OU/InterWeave#727 (25 work, 9 fix)
merged 4b1ec2030 at 09:37Z, armed on the count rule. Shortened 2026-11-21: the item list and the session
states are in #727's body and commits.

What landed: AGENTS.md is the file of record (pure rename commit), 52 KB from 94 KB; CLAUDE.md is a one-line
`@AGENTS.md` import. Stage 11/10 history went to the new skill .claude/skills/libp2p-connectivity; the review
rules' reasons to the pr-lifecycle skill. devex-tooling supplied the two guards that open the file
(check_required_contexts.sh, check_stage_status.sh, with self-tests) in the same PR. Broadcast INFO 01a1f30c.

Why the file was cut (measured at 7c893ef4f: 93,926 bytes; §1 36 KB, §9 32 KB; no size guard held it): every
role reads it at every launch, and most of its weight was not rules.
- History inside rules: Stage 10/11 findings, closed stage dates and PR numbers, the RUSTSEC-2026-0459
  narrative, incident anecdotes. The rule stays resident; the why goes to a skill or an ADR history note,
  because rationale belongs in records and one lane's history is loaded by that lane only.
- Text behind the fleet's rules: "fan-out only when the user asks" contradicted agent-fabric ADR-005 rule 11
  (delegation is the default); under-eight arming named the owner alone though architect-cto's word arms
  since 2026-10-19; the inbox watch was still a Monitor; a relay setup file was named that does not exist.
- Text restating the launch prompt's team section and the gzcoord skills (§12): cut to the project's own
  lines. Review finding F7 on that cut was deferred for the same reason: the fleet's skills hold the mechanics.
- One real contradiction, not history: §5 said Kademlia is default-enabled when configured while §1 says no
  build ships the default until ADR-0034 §7's gate is decided; §5 reworded to match.
- Section numbers were kept so every "§9" citation elsewhere still points at the right section.

Why the rename took the shape it did: I recommended the stub; the owner first said "if the harness reads
AGENTS.md natively, remove CLAUDE.md"; the harness check below showed removal would silence the rules, and
the owner then chose the stub now and removal later. The two guards that OPEN the file had to change in the
same PR or main would break, hence devex-tooling's supply (their self-test finding F9 I fixed on the owner's
"fix", and they accepted it). I had recommended leaving ADR history notes and closed records as written,
being records of what was true then; the owner overruled that after the merge (j784 below). I also edited
comment text and one test message string in crates/ and tests/, other lanes, said in the PR body.

Why a stub and not a removal (harness check, docs + CLI 2.1.322): AGENTS.md is read natively only when NO
CLAUDE.md, .claude/CLAUDE.md or CLAUDE.local.md stands in the working directory or any directory above it. The
workspace's projects/CLAUDE.md stands above every working copy, so removing InterWeave's CLAUDE.md alone would
leave every session without InterWeave's rules. Both load only under the per-user setting "Project
instructions" = claude-md-and-agents-md, which is the launcher's, so fabric-coordinator's (their j983: set
through the launcher's rendered user settings, verified in a live worktree session, REPLY when live on every
login). A developer's CLAUDE.local.md suppresses AGENTS.md the same way.

Also traced then: fabric-pr arm asks the review class's review on EVERY PR, not only a boundary; a second
engine's review is optional and counted when posted (agent-fabric ADR-054).

**Open: job j784, blocked on fabric-coordinator's j983.** One small PR, on the owner's two answers of
2026-11-19:
- remove CLAUDE.md (check_stage_status's stub check already passes an absent file);
- rename CLAUDE.md -> AGENTS.md in architecture/adr/history (0011, 0034, 0050), in the plan's records
  (BOTTOM-UP-IMPLEMENTATION-PLAN.md, 16), SPIKES.md (1), spikes/ (21 in 11 files) and fixtures/ (3). After it,
  no mention remains outside .agent-fabric/ except CLAUDE.local.md and ADR-0047's file-name example (decide
  there);
- ADR-0049:99's "listed in §9" sentence; the §12 carrier sentence if fabric-coordinator's j984 has sent it.

Care in j784:
1. Plan lines citing "CLAUDE.md §1" for the routes go to the libp2p-connectivity skill, not AGENTS.md §1;
   the plan's "stale clause in CLAUDE.md §1 about mDNS" records an edit to the old file: reword so it stays true.
2. fixtures/identity/ed25519-bip39-entropy-v1.json carries the name inside its WARNING string, a frozen vector
   file (fixtures/** is -text, byte-compared). Before editing run tools/checks/verify_fixture_vectors.py and
   grep for any digest of that file (manifest, provenance, include_str!).
3. spikes/: comment and README text only, never a lock or a result file.

Not mine, still open: fabric-coordinator's j984 (.agent-fabric/ mentions, agent-fabric's integration files).
Raised and not chased: OBSERVATION 01a1f336-b929 to p2p-network-dev-01 (outbound_gate.rs:328 cites §7 for a §4
rule); 01a1f336-bafe to devex-tooling (a --help printing the whole script; fixed in #731).

**2026-11-25 21:40Z: j784 UNBLOCKED.** fabric-coordinator REPLY 01a214a5-0ba2: agent-fabric #706 merged (main
cfd65a1e, verified), the session-start hook gives a working copy's AGENTS.md on every login when no CLAUDE.md
imports it. j784 re-pointed to the #755 branch (my one open PR, 6 work): its commits ride there, and two or
more work commits bring #755 to the minimum of 8, so it arms on the review alone and #763 stops waiting on the
owner's word. The local branch holds an unpushed merge of origin/main (80815f45d); a push needs a full review
against main. Plan, one commit each: (1) git rm CLAUDE.md + AGENTS.md §1 bullet reworded ("There is no
CLAUDE.md here: this file is the instruction file, and the session-start hook gives it ... A CLAUDE.md added
beside it must be the one line @AGENTS.md (check_stage_status.sh)"); both guards pass with the file absent
(run 2026-11-25); (2) architecture/ mentions (history 0011, 0034, 0050; plan 16; SPIKES.md 1) and ADR-0049:99,
which says the two checks are "listed in AGENTS.md §9" though §9 names cargo xtask checks (an amendment
triple); (3) spikes/ comment and README text; (4) fixtures/ with the care above. tools/checks comments are
devex-tooling's: leave. The §12 carrier sentence (j984) has not arrived.

**2026-11-25 21:50Z: j784 four commits pushed on #755 (10 work), review of 80815f45d..b7a3964e3 dispatched.**
47ea8718c (stub removed, §1 bullet), 84bb44a8f (architecture + ADR-0049 A 2026-11-25, its first amendment:
history/0049-amendments.md is new), 27b17d99c (spikes), b7a3964e3 (fixtures). Decided while doing it: five
spike sites quoted a §3 clause ("absent from the feature list rather than merely unused") that AGENTS.md no
longer holds, so they quote §3 rule 5 instead (a renamed citation would have put words in a file that lacks
them); ADR-0047's `CLAUDE.md` example left as written (a naming rule, and §1 still names the file). Owed
after the review: post it, PR body lines for j784, arm on the count rule; then OBSERVATION to devex-tooling
(tools/checks comments and self-tests still describe CLAUDE.md as "now a one-line import";
.claude/settings.json's SessionStart echo still tells a session to arm a Monitor, against the fabric's
background-command watch).

**2026-11-25 22:10Z: REMOVAL HELD, renames stay.** Measured from this session: a dispatched worktree worker
holds AGENTS.md only through the import the session loaded at start, and holds no line of the session-start
hook; the hook's error path (binding refused) also skips agents_md_layer. So removing CLAUDE.md would leave
workers and reviewers without the rules. Stub restored on the branch (parent of e48cafe85); AGENTS.md §1
bullet names the condition (every session AND every subagent given the file without the import).
OBSERVATION 01a214c0-748b to fabric-coordinator (reply expected) asks the fabric to cover a subagent's start
and the error path. j784 stays open for the removal alone, blocked on that answer; everything else of j784
(architecture, spikes, fixtures citations; ADR-0049 A 2026-11-25) rides #755. Review rounds on #755: r1 not
postable (range must start at the last reviewed head c9f127676 or the merge-base), r2 posted but partial
(design/ files of the main merge marked not read: never put a merged-in path out of scope, ask that it be
read), r3 dispatched at e48cafe85. Spike sites now cite the plan's Stage 4 rule (absent from the libp2p
feature list), not AGENTS.md §3. The "owed" line above about arming still holds once r3 is clean.
Coordinator REPLY 01a214c1-7341 (2026-11-25 22:09Z): the two cases are their j1102 (queued, not tonight);
keep the import until j1102 sends a measured result with its control. j784's removal is blocked on user/j1102.

**2026-11-25 22:30Z: #755 ARMED at 225d8a80b (10 work, 18 fix) on the count rule**, j854 deferred in the arm
(it waits on this PR). Full review from the merge-base posted at 3e884d03, re-review at 225d8a80 clean, the
partial round's two findings adjudicated fixed. OBSERVATION 01a214d4-9df8 to devex-tooling (no reply
expected): check_stage_status.sh:162 states the narrower removal condition; settings.json SessionStart line
still says Monitor. After the merge: j784 does NOT close (the removal waits on user/j1102): block it on that
job; j854/j866/j867 close on main as their memories say.

**2026-11-26: #755 MERGED (da42ce054).** j853, j854, j867, j870 done. j784 blocked on job:user/j1102 for the
CLAUDE.md removal alone; nothing else of it is owed. devex-tooling's #765 (their j372) carries the two stale
texts; my word given at b0cad4cf.

*Observed 2026-11-21 (architect-cto)*
