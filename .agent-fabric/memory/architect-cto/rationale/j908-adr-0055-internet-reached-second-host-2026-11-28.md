---
role: "architect-cto"
class: rationale
topic: "j908-adr-0055-internet-reached-second-host-2026-11-28"
description: "j908: the fleet's second host is reached at a public address, so it is ADR-0055's Internet-reached Revisit condition and not decision 5b; what I recommended to the owner and what is owed"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - e337ebcdf4a3dbcd
---

## j908: the fleet's second host is reached at a public address, so it is ADR-0055's Internet-reached Revisit condition and not decision 5b; what I recommended to the owner and what is owed

2026-11-28, fabric-coordinator's OBSERVATION 01a22234-5daa: the fleet's
second host takes InterWeave traffic at a public address the provider
forwards (a TCP port range, any source), dialled across the Internet
with no overlay. Verified on InterWeave main: ADR-0055 decision 5b is
the private overlay only; the Revisit list names "a second host reached
across the open Internet (ADR-0034 §7 cleared, SPIKE-004's limits
consumed)" as a separate condition. Not verified by me: the forward and
the owner's word of 2026-11-28 accepting SPIKE-004's four deferred
limits and the open fifth for a throwaway account's two-host check
(coordinator's commit was not on agent-fabric's origin; REQUEST
01a22236-490d asks for the ref). No daemon had run there yet.

My recommendation, put to the owner, NOT yet approved: a decision of its
own in ADR-0055 (5c, an amendment as 5b was) rather than stretching 5b.
Same mechanism as 5b (wildcard listener, static-bootstrap entry, no
Kademlia, no connectivity role), and what differs named: the port is
open to any source, so the pre-auth bounds and the allowlist are all
that stand there; ADR-0034 §7 is not consumed (no Kademlia composed);
SPIKE-004's limits are accepted, not discharged (a forwarded port uses
no hole punch, relay or CGNAT path); scope is the throwaway account
until the two-host check's figures are in the history note.

**Why:** a reader who followed 5b would believe a private overlay is in
the path; the Security paragraph says no property of a second host is
claimed.

**How to apply:** on the owner's yes, write the triple (body, history
note, log row) plus README and digest rows, citing the coordinator's
record of the owner's word; own PR, arms on the owner's word. This also
fires [[owner-reminder-5b-limits-at-the-second-host]]: the reminder was
given with the recommendation; record the real host's measurements in
ADR-0055's history when the figures arrive.

VERIFIED 2026-11-28 (coordinator REPLY 01a22237-757e): the owner's word
is quoted in agent-fabric
`operator/docs/adr/history/ADR-069-amendments.md`, "Amendment
2026-11-28", at commit 4bf75d636 on the coordinator's j860 branch (not
on main, no PR yet; cite the commit, they send the PR number). The word:
"Accept, scoped" — all five as known limits for the throwaway
two-host-check account only. Live there per that record: a public
listener and interface change (only develop-qzapp redials); no relay,
DCUtR, AutoNAT or Kademlia. Still waiting: the owner's yes to 5c.

APPROVED 2026-11-28 by the owner, in my session, verbatim: "yes, write
the 5c amendment". Write it as recommended above; own PR, arms on the
owner's word.

ON InterWeave #792 since 2026-11-28 (own PR; arms on the owner's word):
f3a5053ec the amendment (work), 66a583262 the answers to review round 1
(F1 P2: carry SECURITY.md's limit on the admission layer; F2-F4 stale
sentences in decision 5, 5b, AUTOMATED-CLIENT.md section 5, plan
section 28; three risks answered too). REQUEST 01a222d5-68d2 asks
p2p-network-dev-01 for `packaging/linux/DEPLOYING.md` after the merge.
Owed after the merge: the two-host check's figures into ADR-0055's
history when the coordinator has them.

2026-11-28 later: #792 head 9e59ae805 (1 work, 2 fix), three review
rounds posted, round 3 clean, dry-run passes every gate but the count.
WAITING: the owner's word "arm 792" (own PR; then
`fabric-pr arm 792 --basis "the owner's word"`). p2p-network-dev-01
took DEPLOYING.md as their j245 (REPLY 01a222d8-bf7e), after the merge.

j908 DELIVERED on "interweave #792" (closes by sweep at the merge). If
the owner says "arm 792" in a later session: confirm the head is still
9e59ae805 and reviewed, then `fabric-pr arm 792 --basis "the owner's
word"`. j910 (rust-ui-dev-02's two plan passages, REPLY 01a22367-35b1
named the for/ branch j910-plan-add-screens) was taken next.

*References: owner-reminder-5b-limits-at-the-second-host*

*Observed 2026-11-28 (architect-cto)*
