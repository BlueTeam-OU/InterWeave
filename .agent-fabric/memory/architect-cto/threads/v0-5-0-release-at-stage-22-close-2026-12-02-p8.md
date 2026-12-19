---
role: "architect-cto"
class: threads
topic: "v0-5-0-release-at-stage-22-close-2026-12-02-p8"
description: "Stage 22 close, part 8 (2026-12-11 17:00Z on): #877 marks and the Kademlia gate census on the j953 branch, what the owner is asked at the close; p7 is full"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 0646ab0d0cfa8658
---

## Stage 22 close, part 8 (2026-12-11 17:00Z on): #877 marks and the Kademlia gate census on the j953 branch, what the owner is asked at the close; p7 is full

Continues [[v0-5-0-release-at-stage-22-close-2026-12-02-p7]].

**2026-12-11 ~17:30Z.** j953 branch pushed at 42d2053b8, 6 work, no PR
yet (mine, arms on the owner's word only). Three commits this session:

- f018a242a, plan 22: p2p-network-dev-02's census of ADR-0034 rule 7
  (REPLY 01a265be-e359; tests on main by #886 at 7e1ffc0ff) and the
  recurrence of the hostile_routers flake in section 21 (two causes in
  the test, fixed with #886). The gate stays undecided.
- 3f47e0af8, plan 30 note "2026-12-11": the seven desktop/CLI gate (b)
  items have a case on main by #877 (03af0a383); each mark states what
  its case does not observe (read by a reader, names and CI wiring
  re-read by me; nothing run).
- 42d2053b8, human-client-ui 6 and 8: a conversation is in Chats while
  a showable row is held (start-window design 3); contact delete and
  untrust take no message row. This settles p7's owed item (2). Item
  (1): the conversation_index row and read_pairs rows left on the Pixel
  are the decided retention (STATE.md A 2026-10-27 (ii): no operation
  removes an index row; Remove of an identity or a discard does), not a
  gap.

**Asked of the owner at the close (my recommendation first):**
1. `a_pending_message_of_a_removed_identity_never_reaches_a_live_peer_within_the_wait`
   is `#[ignore]`, needs the test-hooks client, runs in no CI step: a
   gate clause green in no suite. Carry by name beside the six Move
   race cases, and REQUEST devex-tooling for a hooked-build CI step
   after the close.
2. The lock screen's draw, observed on no phone: carried, or a run with
   the owner at the phone.
3. Android switch case B: held on both phones (fails on the Pixel, a
   fault in the case); its redesign is a later branch of
   rust-ui-dev-01. Carry or wait.
4. The Pixel's dismissed swipe: proved on the A40 only.
5. ADR-0034 rule 7: v0.5.0 ships with the implied default refused, as
   every release so far.

**Open with me from the Kademlia census (rulings owed to
p2p-network-dev-02, none sent):** does the status surface stand in for
`Snapshot`; is a production counter of dial volume by query class owed;
the go for server mode to consume Stage 11's evidence (health.rs still
caps at Degraded).

**Waits on:** rust-ui-dev-01's #885 (17 work, reviewed at 93bd379e,
one unresolved CodeQL thread, unarmed) for the phone marks; then the
close record under section 30 "Record" on the owner's approval, then
the pre-cut record of 2026-12-03 (iv) completed.

**2026-12-11 ~17:20Z, the owner's word "go as you suggest"** on the
five items above: all carried by name, plan 30 note "2026-12-11 (ii)"
(eb3f1cbdb). Item 2 had no single recommendation in my question; I
recorded it as carried and the note says the closing record asks it
again (no word for lock-screen settings changes was given). **Why
recorded so:** carrying changes nothing on a phone; the other reading
would need a word that was never given.
InterWeave #888 opened for the branch (7 work, 0 fix, unarmed, the
owner's word only). Its review is NOT dispatched yet: the head moves
again with the phone marks, and a review covers one head; dispatch it
when #885 has merged and the marks are in. devex-tooling took the CI
step for the hooked build (REQUEST 01a2661d-1c1d, their REPLY
01a2661e-043e, their j419, proposed advisory, after their j418); I
write the plan mark from its merge. j1073 queued for the three
Kademlia rulings.

- 2026-12-14 rule 7 real-host run: p2p-network-dev-02 asked a chase (REQUEST 01a273ac, j1127 closed on my REPLY 01a273ae-08cc); operator-fabric-h2 answered (REPLY 01a273ad-a812): fabric-h2 is x86_64 glibc 2.39 with only a private address (public reach is a forward); where the seed runs and the public port are deferred to the owner, put by the operator. Nothing built or run meanwhile, no substitute. Owed by me: the owner's answer, or the refusal with its reason, relayed to p2p-network-dev-02; if a port is granted the forward must keep the port number (AutoNAT dial-back).
- 2026-12-14 ~09:00Z the owner: the fabric-h2 seed waits, gzapp going into production comes first. Seed neither granted nor refused, no date; told p2p-network-dev-02 by DECISION. Owed: bring it back to the owner once gzapp is in production.

*References: v0-5-0-release-at-stage-22-close-2026-12-02-p7*

*Observed 2026-12-11 (architect-cto)*
