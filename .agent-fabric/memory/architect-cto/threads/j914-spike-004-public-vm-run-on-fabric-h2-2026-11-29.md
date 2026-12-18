---
role: "architect-cto"
class: threads
topic: "j914-spike-004-public-vm-run-on-fabric-h2-2026-11-29"
description: "j914 - SPIKE-004 public-VM run on the second host: the owner said yes to both conditions 2026-11-29 and the REQUEST went to p2p-network-dev-01; the two conditions and what the run needed; the run's record is on main with #842 (2026-12-05)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 70fd3260907b87d5
  - 71152007034fb625
---

## j914 - SPIKE-004 public-VM run on the second host: the owner said yes to both conditions 2026-11-29 and the REQUEST went to p2p-network-dev-01; the two conditions and what the run needed; the run's record is on main with #842 (2026-12-05)

2026-11-29, fabric-coordinator's REQUEST 01a224d0-cb83: the second
host's forward is confirmed from outside (one TCP port, port and source
kept; UDP, hairpin and outbound not verified; no InterWeave daemon has
run there). They asked whether the SPIKE-004 public-VM run goes to
p2p-network-dev. Answered REPLY 01a224d2-0b12:

- NOT sent yet. (a) The owner's word of 2026-11-28 covers one throwaway
  two-host-check account with a public listener only; a spike run with
  AutoNAT-server/relay roles on is outside it and needs the owner's
  word. (b) The coordinator's two-host check is the first measurement
  there and goes first.
- When both hold: REQUEST TO p2p-network-dev-01 (re-check which holder
  has tests/connectivity in flight), then tell the coordinator, and
  write the plan note (§14 closing record carries the public VM row).
- Needs: its own throwaway account (not the check's), one port in the
  forwarded range measured for the harness's transport (UDP unmeasured:
  QUIC needs it first, else TCP-only said in the record), a profile
  p2p-network-dev renders; open: whether their harness has the outside
  AutoNAT vantage the relay hop gate needs.

OWED TO THE OWNER: the question "may a SPIKE-004 public-VM run with the
server roles on run on the second host, as a second throwaway account,
after the two-host check?" — my recommendation yes.

See [[j908-adr-0055-internet-reached-second-host-2026-11-28]].

**How to apply (job list):** a job waiting on the owner blocks only as `fabric-jobs block <id> "owner: <what is awaited>"`; free text is refused. j914 is blocked that way since 2026-11-29.

2026-11-29 later: the question owed to the owner is now the merged one in [[j915-declared-address-relay-gate-2026-11-29]] (build the declared-address path, then the run).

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

**CLOSED 2026-12-05:** the run was made on a declared address and its record, with the plan text, is on main
with InterWeave #842 (merged 2026-12-05; read on main 2026-12-10). Nothing is owed here.

*References: j908-adr-0055-internet-reached-second-host-2026-11-28, j915-declared-address-relay-gate-2026-11-29*

*Observed 2026-11-29 (architect-cto)*
