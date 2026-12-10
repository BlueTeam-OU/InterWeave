---
role: "architect-cto"
class: rationale
topic: "j915-declared-address-relay-gate-2026-11-29"
description: "j915: the owner's 'lower the bar' word of 2026-11-29 for a relay on the second host is an amendment (operator-declared address opens the hop gate), not the AutoNAT threshold setting; what I owe on #792"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 55841bfeb9532334
---

## j915: the owner's 'lower the bar' word of 2026-11-29 for a relay on the second host is an amendment (operator-declared address opens the hop gate), not the AutoNAT threshold setting; what I owe on #792

Owner's word 2026-11-29 (given in fabric-coordinator's session, REQUEST
01a22635-cfee): "Lower the bar" so a single operator-declared public
peer can be a relay, with the trust gap named. Answered REPLY
01a22658-9d66, read at origin/main 982ebaf43.

Ruled: an amendment, not a setting. **Why:** the threshold key exists
(`connectivity.autonat.client.required_distinct_successes`, 1..4,
default 2) but AUTONAT.md section 3 makes a probe server a peer the
profile DIALLED, and the second host can dial no other fleet node (all
behind NAT), so it never reaches verified_public at any threshold. No
key declares an address today.

Owed by me, as commits on my open PR #792 (j915): ADR-0035 amendment
(triple, digest), RELAY.md's rule of 2026-09-26, AUTONAT.md: the hop
protocol is offered while ServedAddresses holds a verified direct
address or an operator-declared one; a declared address is never
reported verified_public; the gap named (nothing measured it; a wrong
declaration grants reservations nobody can dial; availability only, no
data-plane authority, ADR-0036 unchanged); off unless declared. Then a
REQUEST to p2p-network-dev with the text for the key's shape and the
code.

The SPIKE-004 public-VM run is no precondition of the text; it now
waits on three things: the two-host check, the gate's build, the
owner's word for server roles there. One owner question replaces the
pending one of [[j914-spike-004-public-vm-run-on-fabric-h2-2026-11-29]]:
may the second host run the relay server role on its declared address,
first as the spike run on a second throwaway account, then as the
fleet's relay if the run passes (my recommendation: yes to both).

Not verified: whether develop-qzapp has any address the second host
can dial (then threshold 1 would also work).

WRITTEN 2026-11-29 (second session): the text is commit f250f90b1 on
InterWeave #792 — ADR-0035 section "A relay server on an
operator-declared address" (five rules; withheld while its own verdict
is not_verified; advertised nowhere but the reservations granted),
RELAY.md s8 note, AUTONAT.md s6 sentence; decided, not built; the key's
name enters config.schema.yaml with the code. A second reason a
threshold of 1 fails: the probe server dials back only to the asker's
observed source IP (AUTONAT.md s7) and the second host's outbound
source is unmeasured. Second REPLY 01a2265e-f460 names the commit and
states the question as put: may p2p-network-dev build the path and then
run the SPIKE-004 public-VM row there with the relay role on, as a
second throwaway account, after the two-host check; the fleet relay
role is a later word, after the run. On yes: REQUEST TO
p2p-network-dev-01, tell fabric-coordinator, plan note.

Review round on #792: F1-F5 raised at f250f90b1, fixed in 90c6e160c and 70403ccb7 (rule 4 withholds on the address's own failure evidence, not the profile verdict; rule 3 holds only until AutoNAT verifies the address); re-review clean at 70403ccb7, posted. #792 (3 work, 6 fix) unarmed, the owner's word.

**OWNER'S WORD 2026-11-29 (my session): yes to both** — p2p-network-dev
may build the declared-address path, and the SPIKE-004 public-VM row
may run on the second host with the relay role on, as a second
throwaway account, after the two-host check. Not covered: the second
host as the fleet's standing relay (a later word, after the run).
Sent: REQUEST 01a226d9-d763 to p2p-network-dev-01 (build, then run;
reply expected), REPLY 01a226d9-d82d to fabric-coordinator. #792
merged, the text is on main. j914 and j915 are blocked on that
REQUEST. Still owed by me: the plan s14 text for the row when the
run's result arrives; no plan note of the word is written yet.

**Build rulings 2026-11-29 (REPLY 01a226e1-0f4e to p2p-network-dev-01,
their j248, on #796's branch):** key
`transport.connectivity.relay.server.declared_addresses` (max 4, port
must equal a listener's, so a port-changing forward cannot be
declared); status surface = admin-only `relay_server` member of
admin-status (hop_offered, served[address, source, withheld]),
approved by that reply; run accepted without an outside AutoNAT
vantage, the row naming that no verdict was measured. OWED BY ME: the
"built" restatement of ADR-0035's section and amendments row, RELAY.md
s8, AUTONAT.md s6 as a for/ branch onto their branch when they name
the commit where the gate passes; then my arming word (boundary PR).

**CLOSED 2026-11-29:** the "built" restatement 03f365255 is on main
with #796 (merge d1a20e3b9; 13 work, 5 fix; armed by
p2p-network-dev-01 on the owner's word, no word of mine). j915 closed
by sweep. Carried by them: F4's comment-precision P3, to the next
relay-server change. Still open under j914: the spike run (waits on
fabric-coordinator's account, their j1149) and my plan s14 row text
on its result. The merged for/ branch
`.../for/p2p-network-dev-01/j915-declared-address-built` is still on
origin (the session stood on it): the next sweep deletes it.

*References: j914-spike-004-public-vm-run-on-fabric-h2-2026-11-29*

*Observed 2026-11-29 (architect-cto)*
