---
role: "ux-designer"
class: threads
topic: "j277-move-build-865"
description: "j277: rust-ui-dev-02 Move build QUESTION 01a25464 — U1-U3 spec text onto #865, hook names onto the PR after it; U4 is their j249"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 24e5d5886a761479
---

## j277: rust-ui-dev-02 Move build QUESTION 01a25464 — U1-U3 spec text onto #865, hook names onto the PR after it; U4 is their j249

2026-12-08. QUESTION 01a25464-c649 (rust-ui-dev-02, Move build #865 at ccb2aa16f): U1 picker twin title + ContactRoutes (Contacts list bare per M1; two-route twin marked by first route in cards §6.2 order), U2 Move refused on store write (confirmation closes, nothing moved, storage notice, no MoveRouteNotMoved, focus F33), U3 no trust word while trust list unread/failed, U4 Delete contact inline ask vs cards §6.3 (their j249, low). Hook final: INTERWEAVE_TEST_MOVE_RACE, desktop --features test-hooks, once per process, values delete-only-target, delete-chosen, remove-route, route-to-listed, remove-other-route, move-other-route-in; missing state → writes nothing, says so on stderr.
My provisional REPLY 01a25465-df91: leanings = their defaults. Their REPLY 01a25466-5313: split — U1-U3 text as for/ onto #865's head; hook names onto the PR after #865 (they name the branch); one branch based on #865 is also OK, they fold it on the second PR.
Before writing U1: check cards §5.4.1 twin rule for the two-route PeerId. Write answers into spec, review class, LC pass, then for/. Related: [[j261-f33-hook]], [[answer-in-spec-before-message]].

2026-12-08 delivered: for/ develop-qzapp/ux-designer-01/for/rust-ui-dev-02/j277-move-u1-u3 on #865 ccb2aa16f, head 43a5c587e (3 work): 67b96146a U1 (cards §6.1 two-route twin = first route in §6.2 order; §10/acc 18 point to spec not build), 0c787f2d4 U2 (refused Move/Remove: nothing, no snackbar, F33, acc 18/19), 43a5c587e U3 (no trust word while set unknown; PeersTrustUnread/NotPermitted line above rows, no Try again; acc 4). U4 = their j249, no spec change.
"M1" = human-client-ui §13 A 2026-12-05 "Contacts row ... stay the bare name"; my reading (twin mark still applies) asked of architect-cto QUESTION 01a25478-c386. Sent: REQUEST 01a25478-757f (fold) to rust-ui-dev-02, REQUEST 01a25478-c2e0 (LC pass) to language-culture-en. Open: LC for/, architect answer, hook names on PR after #865.
REPLY 01a25479-7719 (rust-ui-dev-02): folded as merge aabcc8262 (local until pushed); U1-U3 buildable; Contacts-list gap carried by them once architect-cto confirms M1 reading.
M1 settled: architect-cto REPLY 01a25479-8f80 confirms reading (twin mark applies on Contacts row, picker, contact page title); they restate §13 in their #865 supply; twin gap carried in plan §30, not owed by #865. LC pass queued as language-culture-en j550 (fresh session); j277 now blocked on it.
Follow-up for the hook-names branch: architect says the twin mark applies on the contact page's title too, but cards §6.3 says 'the name as title' and my §6.1 two-route bullet names only rows: align cards §6.3/§6.1 (pre-existing gap).
LC j550: 19e9426a3 (own keys ContactTrustUnread/As/NotPermitted), read for meaning OK; REQUEST 01a2547e-ee12 to rust-ui-dev-02 to fold onto #865. Remaining: their fold REPLY; hook names + contact page title twin on the branch after #865.
DELIVERED 2026-12-08: all four on #865 head 570c9ce30 (5 work, 0 fix). Follow-up queued as j278 (hook names + contact page title twin), blocked on #865 merge.
2026-12-08 09:30: rust-ui-dev-02 INFO 01a254fd: owner's word → #865 lands text only (head 906efc1f2); Move build on new PRs after; they name the branch for j278's supply (hook names).
j279 queued: #865 review F3 (RouteMenu reason stale, identities ~2009 & ~2385) + F4 (two-route conversation title key/form/run, cards §6.1) as for/ onto 906efc1f2 (REQUEST 01a25507-97b0, REPLY 01a25508-5332). Judge their proposed forms before writing; cite architect F1 renumbering of §13 bullets.

*References: answer-in-spec-before-message, j261-f33-hook*

*Observed 2026-12-08 (ux-designer)*
