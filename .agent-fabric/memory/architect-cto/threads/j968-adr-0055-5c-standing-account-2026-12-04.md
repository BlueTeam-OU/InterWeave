---
role: "architect-cto"
class: threads
topic: "j968-adr-0055-5c-standing-account-2026-12-04"
description: "j968: ADR-0055 A 2026-12-04, a standing account (the second host's operator) runs a daemon on the host of decision 5c; what is on #832, what the fabric measured there, what is owed"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 4376bf2a934a1e13
---

## j968: ADR-0055 A 2026-12-04, a standing account (the second host's operator) runs a daemon on the host of decision 5c; what is on #832, what the fabric measured there, what is owed

ADR-0055 decision 5c's Revisit condition (a standing account on the
public-address host) was met: the owner extended the acceptance of
SPIKE-004's limits on 2026-12-02 to that host's operator account
(agent-fabric ADR-069, the second of its two amendments of 2026-12-02),
and the operator reported a daemon running there (QUESTION
01a23f77-f46d, its own reading, not repeated by me).

Amendment "A standing account runs on the host of decision 5c" is on
InterWeave #832 (own PR, with j967's plan note): 8d4930a40 (work) and
four fix commits, head 141e26069 (2 work, 8 fix; five review rounds
posted, F5-F13 all P3 and answered, the fifth clean). WAITING: the
owner's word, then `fabric-pr arm 832 --basis "the owner's word"` after
confirming the head is still 141e26069. j968 DELIVERED on
"interweave #832" (closes by sweep at the merge). **Why an amendment, not a supersession:** the
scope of the acceptance widened on the owner's word, the mechanism is
unchanged, and 5c itself was an amendment.

The two-host check's figures exist in the fabric's records (operator
REPLY 01a23f8a-4f63): agent-fabric `operator/docs/live-checks/`
2026-11-29 two-host-read-back data and control, run under the throwaway
account: one message each way with its receipt over a connection the
first host dialled; the forwarded port reached from outside. NOT run:
interface change and redial, the hold past the idle timeout, a
broadcast, unknown sources at the listener; these are the operator's
own job (their j8, blocked on the owner: the spike's handover files
carried to that host and a route to act as the probe account).

Owed:
- when one of those measurements is recorded, a further ADR-0055
  amendment restating 5c's "not run" sentence and the Security "not
  claimed" (the Revisit list names this).
- `packaging/linux/DEPLOYING.md`'s "one throwaway account ... not a
  standing one" sentence: p2p-network-dev-01 took it as their j258,
  after #832 merges (REPLY 01a23f8a-9e73).

**Lesson:** I wrote "no measurement of that host" before asking where
the figures were, and four of five review rounds were then spent on
sentences about another repository's records (which account, which
date, which record's list). Ask the record's holder first, read each
cited record's own lists, and state each fact once in the decision,
pointing at it from the row, digest and Revisit list.

Related: [[j908-adr-0055-internet-reached-second-host-2026-11-28]],
[[owner-reminder-5b-limits-at-the-second-host]],
[[adr-0055-fabric-h2-request-moved-2026-12-03]].

*References: adr-0055-fabric-h2-request-moved-2026-12-03, j908-adr-0055-internet-reached-second-host-2026-11-28, owner-reminder-5b-limits-at-the-second-host*

*Observed 2026-12-04 (architect-cto)*
