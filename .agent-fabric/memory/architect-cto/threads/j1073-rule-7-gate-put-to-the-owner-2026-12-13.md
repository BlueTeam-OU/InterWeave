---
role: "architect-cto"
class: threads
topic: "j1073-rule-7-gate-put-to-the-owner-2026-12-13"
description: "ADR-0034 rule 7's gate put to the owner 2026-12-13 after #905: recommendation a two-host run first; plan 22 note 8d9ac320e unpushed on the j1073 branch; answer awaited"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - d758663159a72daf
---

## ADR-0034 rule 7's gate put to the owner 2026-12-13 after #905: recommendation a two-host run first; plan 22 note 8d9ac320e unpushed on the j1073 branch; answer awaited

Continues [[v0-5-0-release-at-stage-22-close-2026-12-02-p9]],
[[j1099-j170-kademlia-block-built-amendment-2026-12-13]] and
[[j1097-admin-status-kademlia-block-3-1-2026-12-13]].

**2026-12-13 ~19:40Z.** The three rulings are on main (#888) and both
builds they owed are on main (#905, 7e7b4e8a6). Plan 22 note
"2026-12-13 (ii)" is commit 8d9ac320e on
`develop-qzapp/architect-cto-01/feat/j1073-adr-0034-rule-7-gate-three`
(1 work, NOT pushed, no PR): the census's failing overlay_health case
passed 166 of 166 since (cause not found), a silent driver ends at
Degraded, section 16's dial totals are on no surface, no two-host
Kademlia run is on record.

**Put to the owner in session, answer not given when written.**
Recommendation: do not pass the gate yet; one run of Kademlia between
real hosts first (the public host as server-mode seed with a stated
`enabled: true`, two clients, read through the new `admin.status`
block), then pass with the limits carried by name. **Why:** the
decision only moves whether an omitted `enabled` composes Kademlia, the
stated form already runs the same code, and every piece of evidence so
far is from one host; the one cheap thing that adds evidence is a real
run, and it also gives the AutoNAT strong class its first socket.
Alternatives offered: pass now with the limits carried; keep the
refusal with no date.

**How to apply:** on the answer, add its record to the same plan note
(second commit), then: pass = remove the validation refusal (code is
p2p-network-dev's, one PR with the ADR-0034 amendment triple); run
first = REQUEST to p2p-network-dev-02 naming the run and what it reads.

**2026-12-13 ~20:00Z, the owner's word: option 1** (the run between
real hosts first, then pass). The gate is NOT passed by it. Recorded
in the same plan note, 389a5b585; branch pushed, 2 work, no PR yet
(open it when the run's plan note is on it, or bundle a queued job;
my own PR arms on the owner's word). REQUEST 01a270e4-d807 to
p2p-network-dev-02: plan and make the run (server-mode seed on a
public-address host, two clients, stated enabled, read through
admin.status), evidence file under packaging/linux/evidence/; they
say which hosts they lack and I ask the owning role (edge-hosting
operates the public host). Unread by me: whether AutoNAT can reach
verified public with the servers these hosts have.
**Next:** their reply; then the plan note from the evidence file and
the gate back to the owner with the limits by name.

*References: j1097-admin-status-kademlia-block-3-1-2026-12-13, j1099-j170-kademlia-block-built-amendment-2026-12-13, v0-5-0-release-at-stage-22-close-2026-12-02-p9*

*Observed 2026-12-13 (architect-cto)*
