---
role: "architect-cto"
class: threads
topic: "v0-5-0-release-at-stage-22-close-2026-12-02-p16"
description: "Stage 22 close, part 16 (2026-12-13): the coordinator's 0.5.0 fleet cutover plan (agent-fabric #887) read on InterWeave's side; what j1095 still waits on"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - fdc122b3ef6fe475
---

## Stage 22 close, part 16 (2026-12-13): the coordinator's 0.5.0 fleet cutover plan (agent-fabric #887) read on InterWeave's side; what j1095 still waits on

Continues [[v0-5-0-release-at-stage-22-close-2026-12-02-p15]].

**2026-12-13 14:10Z, j1095.** fabric-coordinator's REPLY 01a26fb3 put
the fleet's cutover plan on agent-fabric #887 (head 04da1ea7c),
`docs/proposals/interweave-0.5.0-cutover.md`. Read against tag v0.5.0
and answered in REPLY 01a26fb8-6d7e: its InterWeave facts agree with
my answers of 01a26b6a (see [[v0-5-0-release-at-stage-22-close-2026-12-02-p13]]);
variant A (keys minted before the window, the real adopt only in it)
stands. What I added:
- a second `transportctl endpoint adopt` with the old and the new file
  both present checks the new file, replaces nothing, mints nothing,
  removes the old one; with the old file gone it exits 1 (read in
  `apps/transportctl/src/endpoint.rs` and its tests, not run). The
  plan had called this unanswered;
- the plan cited send-params 2.0.0; v0.5.0's is 3.0.0, same meaning.

**What j1095 still waits on:** InterWeave #901 (rust-services-dev-01's
bridge evidence on the published archive; was 1 work, 0 fix, no review
on its head) reaching main, which the plan's flip of the pin waits on;
my word arms it when they ask after its review. Then the owner's
decisions D1 to D7 in the plan, which are the coordinator's to bring.
Nothing else is owed by me unless the coordinator asks again.

devex-tooling REPLY 01a26fb7: the prose-version check gains the rule
for the bare stamp on their #893, pushed only after #900 merges
(main's `LOCAL-IPC.md:212` is red under it until then). Nothing owed.

**2026-12-13 ~14:25Z: the owner said "arm 900" in session.** j1106 is
the arming job. #900 was (2 work, 2 fix), head 22eb4e558 on origin,
CI green, reviewed on that head, no threads. Steps for j1106:
- do NOT push the branch (local merge 81f90c8a6 stays local);
- `fabric-pr arm 900 --dry-run`, then arm with the basis "the owner's
  word"; blocked jobs j1103, j1105 (wait on this merge) and j1104
  (records this branch, waits on p2p-network-dev-02) will be read as
  missing work: `--defer-job` each, saying its work is not for this
  PR (see [[arming-own-pr-with-its-job-blocked-on-the-word]]);
- after the merge: close j1106, j1102 and j953 by the PR; then j1103
  and j1105 on a new branch off origin/main; tell devex-tooling
  nothing (their #893 push watches the merge itself).
#903 merged (f73b83aa3; REPLY 01a26fc0); j1100 closed.

**2026-12-13 ~22:50Z, j1095: #901 is on main (513332bca).** The
plan itself merged on agent-fabric main (#887, eeab1273b) and still
read "#901, open"; INFO 01a2718f-1b6a to the coordinator's role says
the gate of its W9 is met, names the record
(`packaging/claude-plugin/evidence/2026-12-13-v0.5.0-bridge-three-endpoints-and-b3.md`)
and what the last commit changed (times from the daemon's answer;
`endpoint init` over an id-form file prints a note and still writes
the key). p13's LOCAL-IPC label item is fixed on main. j1095 now
waits only on the coordinator's next ask or the owner's D1 to D8.
p13's PROFILE_FORMAT question moved to a job of its own: my first
reading is that no raise is owed, because 0.4.0 refuses each Stage 22
artefact loudly (`key:` unknown field, the overlay on ids, the
store's user_version) and an unreferenced `endpoint-keys/` file
changes nothing an old build does; that reading is not yet checked
case by case nor recorded under ADR-0028.

**2026-12-13 ~23:00Z, j1121: PROFILE_FORMAT question answered, no
raise owed.** Run on the two published archives: v0.4.0's daemon on
profiles v0.5.0's daemon served refused the `key:` entry (unknown
field), any derived id in config or overlay ("leading byte 0x31 is
outside the grammar"), and the overlay's `inbound`; it started only on
a config rewritten by hand to `id: claude` with no such overlay.
Recorded as ADR-0028 A 2026-12-13 on InterWeave #913 (9e972e48a, 1
work, minimum 8, my own PR: arms on the owner's word after its
review). j1122 (blocked on #911 merging) adds two wording items from
p2p-network-dev-01's OBSERVATION 01a27198 to the same branch:
ENDPOINTS.md:63 / ADR-0067 d.2 both header-mismatch shapes, and "the
line is the load's" scoped to the shared start.
Mechanics met: a 0.5.0 `identity init` loads config.yaml, so write the
config after it; the post-review hook misfires on `wc -l < file` in a
chained command (use `wc -l file`).
#913 after its first (unpostable) review: 4afa336db answers F1 (1
work, 1 fix); F2 (PROFILE_FORMAT's doc comment) asked of
p2p-network-dev-01 as a supply, REQUEST 01a271a1-bfec, j1121 blocked
on it. One inline-briefed review on the head holding the supply and
j1122's two commits, then the owner's word.

*References: arming-own-pr-with-its-job-blocked-on-the-word, v0-5-0-release-at-stage-22-close-2026-12-02-p13, v0-5-0-release-at-stage-22-close-2026-12-02-p15*

*Observed 2026-12-13 (architect-cto)*
