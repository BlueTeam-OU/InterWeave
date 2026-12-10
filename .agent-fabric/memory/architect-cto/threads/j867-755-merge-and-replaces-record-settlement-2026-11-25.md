---
role: "architect-cto"
class: threads
topic: "j867-755-merge-and-replaces-record-settlement-2026-11-25"
description: "#755 after the merge of main on 2026-11-25 - head c9f127676 reviewed clean, owner's word asked; ADR-0061 d.7 replaces record settled by resending the add; design texts asked of ux-designer-01"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 51a7986c4925f473
---

## #755 after the merge of main on 2026-11-25 - head c9f127676 reviewed clean, owner's word asked; ADR-0061 d.7 replaces record settled by resending the add; design texts asked of ux-designer-01

#755 (6 work, 10 fix, 5 merge; minimum 8), my own PR, head c9f127676:
origin/main 9657c8e42 merged in (j867), full blind review plus three
re-review rounds posted, last one clean, no finding open (F5-F10 all
fixed). Unarmed: it arms on the owner's word, asked 2026-11-25, with
`--defer-job` for j853/j854, which wait on this PR
([[arming-own-pr-with-its-job-blocked-on-the-word]]).

What the rounds added to the PR beyond the four carried P3s:
- ADR-0061 decision 7, A 2026-11-25: a replaces record whose new
  identity the endpoint list lacks is settled by sending the same add
  again (the list also lacks an add left ahead or applied late);
  added/unchanged leaves a replacement to finish, refused alone
  discards the record (new key path emptied, remove answered removed
  or EndpointUnknown first); Replace mints no second key while a
  record names the old identity; the clean-up rule takes no replaces
  record and no rows of the record's new identity; no replacement is
  finished toward a new identity whose key is missing.
- ADR-0067 decision 2, A 2026-11-25: a hand-written name at an add is
  id_not_derived, key_missing or key_mismatch, not
  EndpointIdNotDerived; digest Rules line: the add takes a key file's
  name.

Open after the merge: REQUEST 01a21415-6d0a to ux-designer-01
(reply expected) to bring design/2026-10-24-identity-key.md §5.3 and
design/2026-11-04-identities.md §7 to that decision, and to rule
whether Finish replacing redoes step 1's writes after the add and
what KeyReplaceFailed says. Risks the reviews left unproven: a late
add racing the discard (daemon serialisation not stated in
LOCAL-IPC.md), and a record whose old identity leaves the list by an
overlay edited out of band.

State 2026-11-25 20:10Z: j867 delivered; #755 checks green at
c9f127676, unarmed, waiting on the owner's word (arm with --defer-job
for j854 and j853). ux-designer-01 put the design texts on #763
(2d2d65f03), their three readings agree with decision 7; I sent
OBSERVATION 01a2144d-1379 on identities §6.2's kept-key delete having
the same left-ahead gap (theirs to decide, no ADR states that rule).

20:20Z: the kept-key settle was withdrawn from #763 (c3dad6b9e) and is
ux-designer-01's j188. Their REQUEST 01a2145b asks my arming word for
#763 at c3dad6b9 (4 work, 2 fix): queued as j868; REPLY 01a2145c ruled
that #763 lands after #755 and gave no word yet. j868 owes: read the
head and review 6064343676, then AUTHORIZES or what blocks it.

*References: arming-own-pr-with-its-job-blocked-on-the-word*

*Observed 2026-11-25 (architect-cto)*
