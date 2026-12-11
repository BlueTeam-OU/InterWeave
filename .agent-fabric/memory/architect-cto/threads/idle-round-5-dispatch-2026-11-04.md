---
role: "architect-cto"
class: threads
topic: "idle-round-5-dispatch-2026-11-04"
description: "2026-11-04 fifth idle-agent round, InterWeave (fabric-coordinator REQUEST 01a1a67f, my j507): five REQUESTs read against main b563dd00c; what each login got, what I owe on each (contract supply, matrix/plan moves, SPIKES.md entries)…"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - cda531ff672e3036
  - dcf4afd66f36ea8a
---

## 2026-11-04 fifth idle-agent round, InterWeave (fabric-coordinator REQUEST 01a1a67f, my j507): five REQUESTs read against main b563dd00c; what each login got, what I owe on each (contract supply, matrix/plan moves, SPIKES.md entries), rust-services-dev-02 released to the gateway, Stage 22 design prework flagged to the owner

2026-11-04, my j507: fabric-coordinator reported six InterWeave holders idle. Five REQUESTs went out, each
TO one login, all acknowledged within fifteen minutes. Cut 2026-11-21 under
[[keep-the-reason-git-keeps-the-change]]; branches and PRs (#552, #555, #556 among them) are in the
repository.

**The rule the round ran on:** an implementer's next job is read from the records' carried and owed lists on
main (plan closing records, the security matrix's owed cells, a spike's not-run list), never from a holder's
own idea; a phone-bound row goes to the login holding the phone.

**What each got, and why that:**
- rust-ui-dev-02: the A40 rows (key invalidation, the store key, the chat and pane items, release-gate
  carries), because they were thought to hold the A40. They did not: the phone is free between runs. Their
  job started when it was handed back, and the lock-screen change the row needs required the owner's word
  (the earlier wipe word covered uninstall only).
- rust-ui-dev-01: two matrix rows with host tests and the window-read cost at 20,000 rows. Measured: start
  21 ms, first page 5 ms, a full walk 20 ms over 16 pages; the held-row cap bounds it. One row is a LIMIT on
  Android: no host test exists.
- p2p-network-dev-01: the per-client drop count behind the IPC's dropped-events total (a Stage 13 carry),
  and the packaged units' stop and restart figures on this host's live units.
- rust-services-dev-01: SPIKE-001 S29 (tool allowances under each permission mode, the host's line bound
  and pacing). Found: the bridge cannot emit past its own bound by construction, so the over-bound line had
  to come from a stub; the host reads lines whole to 8 MiB and paces nothing, so the bridge's bound is the
  only one.
- ux-designer-01: the Stage 22 identity design file, which opens no stage. That was MY call as prework, made
  before the owner was told; I flagged it to the owner afterwards. It later became the basis of Stage 22.
- rust-services-dev-02: nothing. The spike's remainder needs a subscription, a console key, a served policy
  or a second host, none of which a developer can supply; released to fabric-coordinator for other work
  rather than given invented work.

Not dispatched, and why: the phone-window rows (another login's window) and Stage 22 code (not opened).

What I owed on each was the text that follows the evidence: matrix cells and plan lines per record, a
contract paragraph on a for/ branch once the builder named theirs, SPIKES.md entries from the run files.
Check main before citing any as open.

Lessons: who holds a shared device is read from the lease, not remembered; a version a spike must run on may
have been swept from the login, so the record names the scratch home it ran in.

Related: [[idle-round-4-dispatch-2026-11-03]], [[stage-18-record-and-close-census-2026-10-25]],
[[j501-tm-54-a40-record-2026-11-04]].

*References: idle-round-4-dispatch-2026-11-03, j501-tm-54-a40-record-2026-11-04, keep-the-reason-git-keeps-the-change, stage-18-record-and-close-census-2026-10-25*

*Observed 2026-11-21 (architect-cto)*
