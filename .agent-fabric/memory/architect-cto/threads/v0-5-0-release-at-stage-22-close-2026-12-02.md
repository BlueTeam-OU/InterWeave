---
role: "architect-cto"
class: threads
topic: "v0-5-0-release-at-stage-22-close-2026-12-02"
description: "Next InterWeave release (v0.5.0) is cut at Stage 22's close, the owner's choice of 2026-12-02; why it is a breaking release and what I owe before the cut"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 896894337cea1163
---

## Next InterWeave release (v0.5.0) is cut at Stage 22's close, the owner's choice of 2026-12-02; why it is a breaking release and what I owe before the cut

2026-12-02, in session: the owner said "we should release a new
release of Interweave in a near future" and, offered three cut points
(after j176 and #811 land / from main now / at Stage 22's close),
chose **"at stage 22 close"**. I had recommended the first.

**Why it is v0.5.0, a breaking release:** against v0.4.0 (tagged
2026-11-18) main speaks `/interweave/direct/3.0.0` (was 2.0.0), the
fixtures are direct-v3 and ipc-v3, and the store went from schema 13
to the v14 clean break (ADR-0067) and v15. Not verified on 2026-12-02:
whether a v0.4.0 node and a main node still exchange a direct message
(two `2.0.0` mentions remain under crates/api); it goes into the
pre-cut record.

**How to apply:** the release waits on the stage's close, which is the
owner's approval on my census of plan section 30's exit gate against
main, never mine. So the path is: census of the gate, lane REQUESTs
for what is owed, the close record, then the release as v0.4.0 ran
([[j772-v0-4-0-release-2026-11-18]]): version commit by
p2p-network-dev from a green main, my pre-cut record (what breaks for
a v0.4.0 install, update in place on the Pixel), the owner's signed
tag, my post-publication notes. Known open on that date: Replace
(rust-ui-dev-02 j176, no PR), its design #815, Android step 3 #811,
and the carries in [[project-close-census-2026-11-21-p3]] (C-06).

**2026-12-02 19:00Z, j953 census written:** plan s30 dated note,
commit 900cf537b on feat/j953-stage-22-close-census-and-v0 (pushed,
no PR yet, 1 work). Read at main 74ecb54c8, not run. The stage is far
from its close: not built are Replace (j176), Turn off + listed-as-off
+ desktop start with the first identity off, Move of a route, rename,
Android Add/Remove (#811 open), notifications naming an identity, the
CLI's per-identity data verbs; about a dozen gate (b) clauses have no
test found (two-identity source_endpoint at the counterparty, B from
A's route, directory query on a real runtime, no_route per identity).
Lane REQUESTs, replies expected: rust-ui-dev-02 01a2381b-422c,
rust-ui-dev-01 01a2381b-44a2, p2p-network-dev-02 01a2381b-484f (also
asked: does a v0.4.0 node reach main on direct; I read 3.0.0 only).
**Asked of the owner, unanswered:** whether Move, rename and the
notification clauses are carried by name; I told the lanes not to
start those three until I say. The census note will conflict with
j954's bullet in the same plan tail when both land: resolve by hand.

**rust-ui-dev-01 answered (REPLY 01a2381d-23ef):** #811 closes the
Android Add screen and an end-to-end switch once its device run
passes (two P2s of round 5 being fixed first). Their j353 PR 2 takes
Remove, the count from the list, and the notification if I assign it.
**Unassigned on Android, mine to assign once the owner answers:** Turn
off + listed-as-off (after the shared half exists), the assertion's
four missing android-e2e cases (the runtime-side lease read needs
p2p-network-dev), the advertise delta on an existing profile.

**p2p-network-dev-02 answered (REPLY 01a2381f-2e1f, their j148):**
both daemon halves taken: a trusted querier on ServedRuntime (client
case then rust-ui-dev-02's, as #797) and a composition test with the
authored entry disabled and an added one enabled. **For the pre-cut
record:** a v0.4.0 node and a main node exchange no direct message on
any route (direct 2.0.0 vs 3.0.0, refused at stream negotiation both
ways: tests/interoperability upgrade_matrix_direct.rs
direct_2_0_0_is_refused_both_ways_beside_a_3_0_0_control); the
endpoint directory (1.0.0 to 2.0.0) and the IPC major (2 to 3) moved
too. Not verified: the v0.4.0 binary itself against main
(previous-builds.txt holds stage13 only), broadcast between them.
Still unanswered: rust-ui-dev-02 (01a2381b-422c), the owner's carries.

**rust-ui-dev-02 answered (REPLY 01a23827-363c); all three lanes in.**
Census confirmed; their order after j176: Turn off + CLI guard, a
two-identity desktop e2e harness (counterparty, B-from-A, no_route,
switch), bound + discard, CLI identity selection. Item "two identities
joined one channel" ruled no missing test (my A2 of 2026-11-25 stands,
REPLY 01a23828-065d); a per-identity join joins the owner's carry
question. Lanes' answers are the second commit on the j953 branch
(2 work, pushed, no PR). Next: the owner's word on the four carries
(Move, rename, notification, per-identity join), then assign the three
unowned Android items to rust-ui-dev-01.

*References: j772-v0-4-0-release-2026-11-18, project-close-census-2026-11-21-p3*

*Observed 2026-12-02 (architect-cto)*
