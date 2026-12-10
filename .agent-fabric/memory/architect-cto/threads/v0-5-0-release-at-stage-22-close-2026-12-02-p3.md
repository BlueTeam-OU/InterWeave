---
role: "architect-cto"
class: threads
topic: "v0-5-0-release-at-stage-22-close-2026-12-02-p3"
description: "j953 Stage 22 close and v0.5.0: state from 2026-12-03 03:30Z on (#821 unarmed awaiting the owner, lanes told, what is still owed before the close record)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 69a4d3530bf6e3a1
---

## j953 Stage 22 close and v0.5.0: state from 2026-12-03 03:30Z on (#821 unarmed awaiting the owner, lanes told, what is still owed before the close record)

Continues [[v0-5-0-release-at-stage-22-close-2026-12-02-p2]] (full).

**2026-12-03 03:30Z.** BlueTeam-OU/InterWeave#821 (1 work, 2 fix; head
9419b7cee; review clean, checks green) is still UNARMED: the owner was
asked arm or hold and has not answered. My own PRs arm on the owner's
word only; the word for #820 does not cover it.

Both client lanes now hold #821's three review changes: INFO
01a239fd-ae38 TO-ROLE rust-ui-dev (start per platform; lost-answer
Join; first-identity replacement clause; and that a refused stored row
must not fail the session open as client.rs ~1805 does for a
configured join).

**Still owed on j953:** the lanes' builds on main (their j198, j359,
j238), then re-read plan section 30's census, the close record for the
owner, then the v0.5.0 pre-cut record. Unruled: can a replaced first
identity be turned on again (rule with the first identity's
replacement). The flaky daemon_link test is rust-ui-dev-02's j199.

j956 moved on: see [[j948-awaited-admin-close-decision-2026-12-02]].

**2026-12-03 05:00Z.** Owner: "arm 821" (armed at 9419b7cee, queued)
and "most rust dev are free to move to next job". BlueTeam-OU/InterWeave#819
merged 6bd749893 (Replace for added identities; j951/j952/j954 swept).
Both p2p-network-dev logins free, no end date. Supplies handed out,
each on a for/<caller>/ branch off main, bounds as the client lanes
gave them (REPLYs 01a23a42-9f07, 01a23a42-d962):
- p2p-network-dev-01: budget callers await close for rust-ui-dev-02
  (REQUEST 01a23a45-5f27; my section 8 commit follows their counts);
  Android advertise-assertion cases, lease read, delta for
  rust-ui-dev-01 (REQUEST 01a23a45-8d21).
- p2p-network-dev-02: session's half of the join (REQUEST
  01a23a45-6919, facade shape agreed with rust-ui-dev-02 first); the
  two-identity e2e harness half (REQUEST 01a23a45-751f).
rust-ui-dev-02 keeps j199; INFO to the lanes naming the split sent.
p2p-network-dev-01's j255 (P3 doc commit) was waiting on the owner:
told to ask me for the word. rust-services-dev logins not asked (in
agent-fabric sessions; nothing of theirs in Stage 22's gate).

**05:02Z: all four supplies taken.** p2p-network-dev-01: j256 (budget
close, branch for/rust-ui-dev-02/budget-close-awaited, first), j257
(Android block, after j256). p2p-network-dev-02: j149 (join's session
half, for/rust-ui-dev-02/join-per-identity-session), j150 (harness,
for/rust-ui-dev-02/two-identity-e2e-harness, after j149). Their j255
is BlueTeam-OU/InterWeave#822, armed on the owner's own word, not mine.

**05:2xZ: BlueTeam-OU/InterWeave#821 MERGED (a090a6251).** A 2026-12-03 (ii)
is on main. j953 now waits only on the lanes' builds.

**05:50Z.** p2p-network-dev-02's j149 DELIVERED: 5b7b0fe3f on
for/rust-ui-dev-02/join-per-identity-session (fold asked of
rust-ui-dev-02). j953 blocked on the six lane jobs. Owner: "do 1 and
2" = my j958 (fresh session, own working copy
interweave-j958-rule-whether-a-replaced-first-identity): (1) rule
whether a replaced first identity can be turned on again; (2) draft
the v0.5.0 pre-cut record; one PR, arms on the owner's word.
Read so far for (1): design/2026-10-24-identity-key.md s5.2
KeyReplaceTurnsOff ("turned off ... cannot send or receive"), s5 step
5 ("The first identity is turned off, as identities s7's Turn off
turns it off"), ~line 768 (first identity turned off by an earlier
replacement can still come in front, its Trust page works), Q-loose
ruled (a) (a key refused only for the folder's mode may be used again
once the folder is private). No sentence found saying whether Turn on
is offered after a replacement. The clause it qualifies: STATE.md A
2026-12-03 (ii) and human-client-ui.md s13 replacement bullet ("the
configuration joins those channels for no identity afterwards").
Breaking list for (2): direct 2.0.0 to 3.0.0, IPC major 2 to 3,
endpoints 1.0.0 to 2.0.0, store v14/v15/v16, update in place on the
Pixel; model the record on the earlier pre-cut records in the plan.

*References: j948-awaited-admin-close-decision-2026-12-02, v0-5-0-release-at-stage-22-close-2026-12-02-p2*

*Observed 2026-12-03 (architect-cto)*
