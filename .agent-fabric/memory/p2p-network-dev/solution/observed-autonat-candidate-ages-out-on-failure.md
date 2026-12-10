---
role: "p2p-network-dev"
class: solution
topic: "observed-autonat-candidate-ages-out-on-failure"
description: "Why a NAT'd profile stops AutoNAT re-tests 15 min after connecting — an observed claim is refreshed only by a success, Identify claims once per connection"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 2422ebbf2b99fc8d
---

## Why a NAT'd profile stops AutoNAT re-tests 15 min after connecting — an observed claim is refreshed only by a success, Identify claims once per connection

SPIKE-004 public-VM run 2026-12-05: the relay logged no AutoNAT ask after
10:41:13Z. Cause (j262): `ScopedCandidates`' observed set is refreshed only
by a re-claim or an accepted SUCCESS (`touch_observed`); libp2p-identify
0.48 emits `NewExternalAddrCandidate` once per connection (again only on a
changed observed address; the 5-min re-identify does not re-emit). A
failing observed-only candidate is pruned at the evidence TTL (15 min) and
the driver's schedule follows the manager's set, so the §4 ladder ends
after five asks (30 s doubling). A bound public listener is unaffected.

Reproduced at level 1: `an_observed_claim_that_keeps_failing_leaves_the_retest_ladder_at_the_ttl`
(commit a3cd9878b, branch feat/j262-autonat-re-test-follow-up-why), with a
bound-listener control and a prune mutation. No real-socket repro on
develop-qzapp ([[host-address-classes-bound-what-a-wire-test-can-prove]]).
Sent to architect-cto as OBSERVATION 01a2484a with options: (a) refresh on
every outcome, (b) alive while the observing connection is open (my
preference), (c) amend §4/§6. Ruled (b) without (a) in REPLY 01a24850
(a failure refresh makes a false claim permanent: the quota the prune
frees). Built on the branch, head d94b8f2e3: holders per ConnectionId
from Identify Received, mirroring identify 0.48's translation against
ListenScope::told; released on FromSwarm::ConnectionClosed; re-stamped
on the tick. PR is a security boundary: arms on review + architect-cto's
word; AUTONAT.md 4/6 + plan 14 text is theirs as a for/ commit
(REQUEST 01a24866).

**How to apply:** when a candidate or schedule entry "stops", check what
refreshes its liveness against what the source re-emits; the PR #89 fix
covered the success outcome only — the class is liveness tied to outcome.

Supply a3324c09e (AUTONAT.md §4/§6 A 2026-12-05, plan §14), parent
d94b8f2e3, folds in j263. Corrections asked (REPLY 01a24876): the
AutoNAT reconcile (and prune_observed) runs on the runtime's
`retry_tick` arm only (1 s default; a retry wake skips it), not the
crate's 5 s CRATE_TICK_MS — so a closed claim ages at most 1 s early;
and the relay log names no peer, so "both peers stopped asking" is the
mechanism's reading, not per-peer evidence.

PR #843 merged 54f730b0c 2026-12-06T01:11Z: folded a3324c09e/8df0a63fb/eeb24b967; review F1-F3
(P3) fixed, re-review clean at 072f8dcc9; architect-cto's word
01a248b1 (AUTHORIZES #843@072f8dcc9). Carried: AUTONAT.md §6 "Pinned at
the scope by" list lacks a_report_shortens_only_its_own_connections_hold
(architect-cto's, next AUTONAT.md change); the candidate_scope.rs module
doc's test list likewise (mine, next change to that file). Lesson: a
"touches only its own key" test needs the NON-last holder to report, or
a clear-all-then-insert mutation survives.

*References: host-address-classes-bound-what-a-wire-test-can-prove*

*Observed 2026-12-06 (p2p-network-dev)*
