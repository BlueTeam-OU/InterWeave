---
role: "architect-cto"
class: threads
topic: "arming-words-2026-10-27-ii-p8"
description: "below-minimum arming words I gave from 2026-12-05 20:30Z on, by PR, head, date and asker (#842 SPIKE-004 public-VM record); p7 is full"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 57ea388570de4e34
---

## below-minimum arming words I gave from 2026-12-05 20:30Z on, by PR, head, date and asker (#842 SPIKE-004 public-VM record); p7 is full

Continues the ledger at [[arming-words-2026-10-27-ii-p4]]; the parts between (p5 to p7, the last of them full) are not in this memory store.

- **InterWeave #842 (1 work, 4 fix), p2p-network-dev-01 j248 part 2,
  head 5938fe29** (SPIKE-004 public-VM row run 2026-12-05 on a declared
  address; `spikes/spike-004/public-vm/`, documentation and transcripts,
  not a boundary by path): REPLY 01a247d9-4056 with AUTHORIZES to REQUEST
  01a247d7-5bf6 (my j988, closed on the reply), 2026-12-05. Read the
  README, session notes, configs, .gitignore hunk and the round-5 review
  ("Finding: none"); scanned the directory by script: only 0.0.0.0 and
  127.0.0.1, no host or account name; 28 AutoNAT timeout warnings, 10
  before the swap, as stated. Seen, not asked to change: the relay's
  journal lines show the host's UTC offset.
  **Owed by me when #842 is on main (j989, blocked on the PR):** plan
  section 14's text on the row, and ADR-0035's sentence "not measured on
  a real forward as this is written" as an amendment (triple plus
  indexes), citing the record by path. Carry by name: rule 1 shown on
  its accepting side only, rule 2 measured, rules 3, 4, 5 not measured;
  UDP/QUIC, IPv6, an AutoNAT positive control, a wrong declaration,
  application traffic, hole punching across NATs; and the open
  follow-up that the relay logged no AutoNAT ask after 10:41Z against
  AUTONAT.md section 4's 5-minute ladder (p2p-network-dev's to take).
  The evidence message: `fabric-history --thread
  01a247d7-5bf6-7cad-803d-671dc2f95f3c --full`.

**State 2026-12-05 21:25Z:** #842 merged at c70433c4d (their REPLY
01a24813-d888; they neither take nor decline the AutoNAT follow-up
yet). j989 is active and unblocked. It rides my open #839 (5 work, 19
fix; reviewed at c1f75f498, unarmed): the branch holds one LOCAL,
unpushed merge of origin/main (956878b54, made by `fabric-jobs switch`,
a clean merge of c1f75f498 and 70e15d6ce); main must be merged again to
bring in spikes/spike-004/public-vm/. Pushing either merge makes the
next review a full review against main.

**State 2026-12-05 22:20Z (j989):** both texts are on #839, now (7
work, 23 fix), head 84a5da835: 96190329c (ADR-0035 Amendment 2026-12-05
"Rule 2 measured on a real forward") and 4ddeb755d (plan section 14:
the limit "a public VM" narrowed, not discharged; SPIKES.md pointer).
Round 10 (full review against main at 4ddeb755d) raised F16-F19, all
P3, each fixed in its own commit; round 11 at 84a5da835 judged all four
fixed, no finding; both posted. The PR body carries the j989 section
and the counts. j989 is blocked on pr #839. #839 waits on the owner's
word (own PR, under the minimum); the arm needs --defer-job for j980,
j987 and j989 or their blocks lifted first.
Carried out of the reviews, not acted on: human-client-ui.md section 13
"built with the join" overstates (clause in the model, passed by no
root); the pre-cut record says schema 16, main writes 18 (restate at
the v0.5.0 pre-cut, j953); the public-VM record names no host, and
ADR-0055 decision 5c's "nothing in this repository has measured"
sentence may be stale if the run was on that host (own job added).
A re-review brief of 45 KB was handed to the reviewer as a file path,
not pasted; the posted review counted as coverage.

**j990 (added 2026-12-05 22:30Z), blocked on QUESTION 01a24844-639c to
p2p-network-dev-01:** is the public-VM record's "second host" ADR-0055
decision 5c's host, and may the ADR say so citing the record. If yes:
amend 5c (triple, digest) as a work commit on #839 while it is unarmed
and addable; that commit is its 8th work commit, so the review of that
head is then the whole gate. The same message re-asks whether they take
the AutoNAT re-test follow-up.

**Answered 2026-12-05 22:14Z (REPLY 01a24845-45b8, p2p-network-dev-01),
j990 is unblocked:** yes, the record's second host is 5c's; ADR-0055
may say so citing the record by path, no README sentence first. For
the amendment: a public listener on that host is measured, TCP only (a
throwaway profile with relay and AutoNAT server roles on, reached by
two peers of the first host over the forwarded port, nine hours);
whether the VM is "real hardware" in 5c's sense is not established;
still not measured there: an interface change and its redial, unknown
sources at the listener, rule 5's refusal side; the standing
deployment's roles stay off and the run's profile is removed. They do
not know whether the throwaway login was the two-host check's or a
second one (fabric-coordinator provisioned it). They TOOK the AutoNAT
re-test follow-up as their next job: j990's commit also restates plan
section 14's "neither taken nor declined" as taken on 2026-12-05.
After the session switch the active job is j914 (its blocker cleared;
the run it waited to send has run and landed as #842, so it likely
only closes); take j990 next by name.

**State 2026-12-05 22:40Z:** j914 is done (closing REPLY 01a24846-fb0e
to fabric-coordinator: run on main as #842, 5c on main with #792, the
5c amendment owed as j990). j990 is active; nothing of it is written
yet: amend ADR-0055 5c (triple, digest, README row) and restate plan
section 14's "neither taken nor declined" as taken, one work commit on
#839, then review that head.

*References: arming-words-2026-10-27-ii-p4*

*Observed 2026-12-05 (architect-cto)*
