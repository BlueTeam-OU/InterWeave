---
role: "architect-cto"
class: threads
topic: "d9-second-host-cannot-dial-back-2026-11-13-p2"
description: "part 2 of 3 of d9-second-host-cannot-dial-back-2026-11-13 (D9: the second host cannot open a connection to the coordinator's host; the owner proposed): j665 DELIVERED 2026-11-13: the §14 A 2026-11-13 paragraph is commit 191e119a1 on…"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 017074603bdd0b4f
---

## part 2 of 3 of d9-second-host-cannot-dial-back-2026-11-13 (D9: the second host cannot open a connection to the coordinator's host; the owner proposed): j665 DELIVERED 2026-11-13: the §14 A 2026-11-13 paragraph is commit 191e119a1 on develop-qzapp/architect-cto-0

**j665 DELIVERED 2026-11-13:** the §14 "A 2026-11-13" paragraph is commit 191e119a1 on
`develop-qzapp/architect-cto-01/for/p2p-network-dev-01/j165-connectivity-hold-rule` (on #657's
head db8ef584a), REPLY 01a1d40c-00af to p2p-network-dev-01 (fold before review; phone at 15 s
until measured). Closes when 191e119a1 is on main. The job guard refused the commit in the
`interweave-j165-connectivity-hold-rule` worktree (j665 was recorded against the j660 worktree),
so it was made detached from the j660 worktree and pushed; the j165 worktree still holds the same
edit uncommitted at db8ef584a — restore and fast-forward it, or sweep it, from a session whose job
owns that copy. Also: rust-ui-dev-01's REPLY 01a1d40b (#658, TM-58 A40 run) says HUMAN-CHAT.md's
Clusters condition has its Android half measured for Latin + U+0301 only — a wording read of that
condition is mine once #658 lands.

**2026-11-13, j667 (REQUEST 01a1d45d-a6d9 from p2p-network-dev-01, acknowledged 01a1d45e-7732):**
191e119a1 is folded on #657; its review changed the hold's rule at 499de9d39 (dialer-first
selection: the connection the lower peer id dialled, then oldest, then lower id, with a residual
limit; a held peer that refused ping is closed once it becomes a relay control peer). Owed: one
commit on top of 499de9d39 on the for/ branch `.../for/p2p-network-dev-01/j165-connectivity-hold-rule`,
architecture/ only — the A 2026-11-13 paragraph restated with the two tests named, and
`architecture/contracts/CONNECTIVITY.md:82`'s list naming the hold — then a REPLY naming it. The
j165 worktree's stale uncommitted copy of 191e119a1 was restored away (same patch-id), so that
part of j666's note is done. Read the code at 499de9d39 before writing.

**j667 DELIVERED 2026-11-13:** commit 8a22993c8 on top of 499de9d39 on the same for/ branch
(architecture/ only: the §14 paragraph with dialer-first selection, the residual limit, the
refusal's control-peer exception, "named after every Swarm event" (re-review F5, 01a1d462), both
tests; `contracts/CONNECTIVITY.md`'s after-freeze list names the hold). REPLY 01a1d481-8e27 to
p2p-network-dev-01. I added a "Not proved" item (the same-connection choice over two real Swarms)
and glossed the peer-id order as `TransportIdentity`'s string order; both theirs to strike.
Closes when 8a22993c8 is on main. `cargo xtask checks` on this account fails only
`check_unused_dependencies.sh` (cargo-machete not installed).

**j668 DELIVERED 2026-11-13 (REQUEST 01a1d482-a64f from p2p-network-dev-01):** commit f034df35c
on top of 8a22993c8 on the same for/ branch (`Answers: #657 F6`, review-fix): the §14 paragraph
reads "named again after every Swarm event that reaches settlement (`settle_outcome`, the only
writer of what the choice reads)". REPLY 01a1d486-55bb. Closes when f034df35c is on main. Made by
resetting the j668 job branch to 8a22993c8, committing there and `git push origin HEAD:<for branch>`;
the `interweave-j165-connectivity-hold-rule` worktree's local branch stays at 8a22993c8 (the job
guard refuses a merge there from another job's session). Still owed: the HUMAN-CHAT Clusters
wording read after #658.

**Owner, 2026-11-13 (evening, asked again in session): YES** to making the kept connection a rule of InterWeave with a test, beside the public port. j662 continued as j681 (queued, high): the decision record is mine, then the REQUEST to p2p-network-dev-01.

**j681, 2026-11-13 (night):** the hold was already on main (#657), so no REQUEST to build went out.
The record is an ADR-0055 amendment (decisions 2 and 5b, AUTOMATED-CLIENT.md row, digest, README,
history) on BlueTeam-OU/InterWeave#665, with the plan's TM-42 sentence corrected after #664 merged.
Five review rounds posted (F1, F5, F6, F7 fixed, round 5 `Finding: none` on 72739ee6). My own PR,
below the minimum: it arms on the owner's word only. fabric-coordinator told (INFO 01a1d6df-ffab).
OBSERVATION 01a1d6e6-acf6 to p2p-network-dev-01: the side "with no address" may learn one from
Identify (not on a 100.64.0.0/10 overlay, which Identify never advertises); they measure it on
their j167 branch and propose the s14 sentence, I supply the wording. Owed separately: j686, the
ADR promoting s14's keepalive rules (the hold is the fourth rule the plan's s21 note names).

Part 2 of 3; starts at [[d9-second-host-cannot-dial-back-2026-11-13]].

*References: d9-second-host-cannot-dial-back-2026-11-13*

*Observed 2026-11-20 (architect-cto)*
