---
role: "architect-cto"
class: threads
topic: "v0-5-0-release-at-stage-22-close-2026-12-02-p15"
description: "Stage 22 close, part 15 (2026-12-13): #900 the v0.5.0 release record reviewed clean at 22eb4e558, waits on the owner's word to arm; two leftovers filed"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 7fa46c7490401610
---

## Stage 22 close, part 15 (2026-12-13): #900 the v0.5.0 release record reviewed clean at 22eb4e558, waits on the owner's word to arm; two leftovers filed

Continues [[v0-5-0-release-at-stage-22-close-2026-12-02-p14]].

**InterWeave #900 (2 work, 2 fix, minimum 8), head 22eb4e558, 2026-12-13.**
Three posted reviews, no finding open (`fabric-pr arm 900 --dry-run`).
It touches `LOCAL-IPC.md`, a security-boundary path, and is my own PR:
it arms only on the owner's word ("arm 900"), basis "the owner's word".
Asked of the owner in session 2026-12-13; j1102 is delivered on the PR.
A later push needs a re-review before the word is used.

Why the record reads as it does (F1-F3, all judged real by the review
class before I answered):
- the version commit 6a92de024 reached main only with #896's merge, so
  "between it and the tag" had to name that merge's other content;
- the APK's attestation is the same attestation as the archive's (one
  subject list); verified by command with a random file as the control;
- a quoted command in a "read by a command" list is the literal
  command, full commit id included, as the v0.3.0/v0.4.0 records do;
- of the 2026-12-11 (ii) post-cut build only the Kademlia block is owed
  before rule 7's gate; the server-mode health's sufficiency is the
  owner's at the gate. I first wrote "both", which the tree does not say.

Leftovers, both pre-existing and outside #900:
- `architecture/docs/architecture/application-envelope-guidance.md:10`
  shows `"from_endpoint": "human"`, which a v0.5.0 client refuses as
  malformed (plan note 2026-12-12). Mine; queued as its own job, for
  the next branch after #900 merges (not added to #900: its head is
  reviewed clean and each push costs a round).
- `check_ipc_prose_versions.py` rule 4 cannot see a bare
  `` `name` X.Y.Z `` stamp: OBSERVATION 01a26f72-184b to devex-tooling,
  no reply expected.

Workflow lesson: `fabric-review save` removes the head worktree; do not
run it while a judging agent still reads that worktree.

**2026-12-13 13:00Z, rust-ui-dev-01 run 17 (REPLY 01a26f7b, their
report, not read by me):** the redesigned switch case passed on the
Pixel at #903's head (88bb67e7b; 14 work, 3 fix). Ruled in REPLY
01a26f7c-3221: the A40 run goes now under the owner's word of
2026-12-10 (my hold of 01a261c3 is met: no accepted card under the
first identity), recorded in the same commit round as the review the
head owes; #903 does not wait on its result (fail = recorded as it
happened; unreachable = "run on no A40" carried). OWED by me: read the
head and its review when they ask the word; the plan marks for the
case on the phones after #903 is on main.

**2026-12-13 13:25Z.** #903: my word given at 67d9ab35c (REPLY
01a26f8b, see [[arming-words-2026-10-27-ii-p11]]); the A40 was not
reachable, carried by name; plan mark is j1105, blocked on #903.
**j1104 (p2p-network-dev-02 REQUEST 01a26f88-6ef5, #905 review F1):**
restate kademlia-integration.md:490 and plan:7164 ("every edge of the
summary") to what the code does. Acknowledged in REPLY 01a26f8c: I
WAIT for their head carrying the code fix (per-round status read feeds
the provider), read the drop path (runtime/mod.rs buffer_informational)
and the feed, then one for/ commit on
for/p2p-network-dev-02/kad-health-summary-feed, parent that head, and a
REQUEST asking the fold. Do not write the sentences before their head
arrives. #900 still waits on the owner's "arm 900" (head 22eb4e558).
The switch to j1104 merged origin/main into the #900 branch locally
(81f90c8a6, unpushed). Do NOT push that branch while #900 waits on the
word: origin's head 22eb4e558 is the reviewed one, and a push would
need a full review against main again.

**2026-12-13 14:05Z.** j1104 prepared, nothing written: at 9a4ccc97c
F1 is real (`announce_connectivity` is the only feed; `publish_state`
reads status and feeds nothing; `buffer_informational` drops at no
base room), and the two named sentences are the only ones in
`architecture/` (grep "edge of th"). Their head had not moved; j1104
blocked on their REQUEST with the fix head. #905 was (7 work, 0 fix).
Coordinator REPLY 01a26fb3: the 0.5.0 cutover plan is agent-fabric
#887 (head 04da1ea7c), `docs/proposals/interweave-0.5.0-cutover.md`;
reading it against InterWeave's side is j1095, taken next.

*References: arming-words-2026-10-27-ii-p11, v0-5-0-release-at-stage-22-close-2026-12-02-p14*

*Observed 2026-12-13 (architect-cto)*
