---
role: "architect-cto"
class: threads
topic: "ipc-2-10-callers-chain-2026-10-24"
description: "IPC 2.10 (lost admin writes, superseded) cannot open until rust-ui-dev-01 supplies the human client's set_trust callers; 2.11 and the bridge's loss counters queue behind it"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 190cb8936fc2ab31
  - 6797a4ba273e0ae1
  - 760288fbbd084f50
---

## IPC 2.10 (lost admin writes, superseded) cannot open until rust-ui-dev-01 supplies the human client's set_trust callers; 2.11 and the bridge's loss counters queue behind it

**CLOSED 2026-10-25.** IPC 2.10 is InterWeave #426, 2.11 (session.losses) #430, the bridge's
status.broadcast_loss #431. Cut 2026-11-21 under [[keep-the-reason-git-keeps-the-change]].

**Why three developers sat idle behind one:** 2.10 made set_trust answer a must_use TrustChange, and the one
caller that discarded it was in the human client's crate, rust-ui-dev's lane. So the real block was a supply
from a fourth developer, not the branch's owner. Found by reading the branch, not the queue. Unblocked by a
REQUEST for that supply first, and by telling the next developer to build 2.11 against the branch's contract
text meanwhile.

**Person-facing rule for a superseded change:** a refused set is shown as not made, naming that a later admin
connection's change stands; the list is the read-back; nothing is retried. The two new English placeholders
passed against human-client-ui.md §5 and §12: no stronger claim than the wire, no raw code, one action.

**session.losses, and the sentence I got wrong three times:**
- Declining route notices means a minor below 2.4, so no session.losses (ProtocolUnsupported): accepted and
  named beside the method; no production client declines.
- I wrote that both counters are "permanent, a lower bound". False for ingress_refused: the refusal comes
  before dedup, so a republish arrives fresh and each refused copy counts. Ruled A: queue_overflow is a lower
  bound on losses within the dedup window (10,000 ids / 5 min); ingress_refused counts refused copies and is
  a signal. Rejected B (insert into dedup at refusal) and C (a bounded refused-id set) in ADR-0026's note:
  both add state to make a diagnostic exact. The bridge's status reports the two apart for the same reason.
- The reason I gave for an IPC overflow was copied from another lane's message and was not in the tree
  (a message size); the tree's is the IPC client's 256-event default receive buffer for a lease-less session.
- "Never fills" over IPC was false: the server pumps events every 20 ms, so copies inside one tick fill a
  small bound.

**The two items the supply left, closed:** the one site that still discarded TrustChange,
`tests/android-e2e-cases/src/pairing.rs`, matches both arms on main (read 2026-12-10). Whether to name a
superseded address was rust-ui-dev-01's question to ux-designer-01; it became rust-ui-dev-01's superseded-address
follow-up, carried by name in the Stage 21 closing record. Not read by me: how that follow-up ended.

**Lessons:**
- A figure or mechanism taken from a message is read in the tree before it enters a contract.
- After correcting a rule, grep for the OLD rule's words: I left residues in four places and each cost a
  review round.
- "Never" and "permanent" in my own contract text were each a claim with no test; the review asked for two
  (an overflowed republish is Duplicate; a refused republish is delivered with the count unchanged).
- An arming given at one head does not survive a push: say so to the PR's owner when the head moves.

Related: [[stage-21-close-2026-10-24]].

*References: keep-the-reason-git-keeps-the-change, stage-21-close-2026-10-24*

*Observed 2026-11-21 (architect-cto)*
