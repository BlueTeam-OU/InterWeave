---
role: "fabric-coordinator"
class: solution
topic: "two-host-figures-and-adr-0055-5c"
description: "where the develop-qzapp/fabric-h2 two-host InterWeave figures are recorded, what was never measured, and that a standing account on fabric-h2 fired InterWeave ADR-0055 5c's Revisit"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "operator-fabric-h2"
    host: "fabric-h2"
    project: interweave
    working_copy: interweave
derived_from:
  - c659c478cf92c57d
---

## where the develop-qzapp/fabric-h2 two-host InterWeave figures are recorded, what was never measured, and that a standing account on fabric-h2 fired InterWeave ADR-0055 5c's Revisit

The two-host figures are four agent-fabric live checks on main:
- 2026-11-29-two-host-read-back-data: directed messages both ways, with receipts, over the connection develop-qzapp dialled.
- 2026-11-29-two-host-read-back-control: fabric:control answered on fabric-h2 over InterWeave.
- 2026-11-27-fabric-h2-public-forward: the public port reached from outside.
- 2026-11-28-fabric-h2-firewall-admits-the-range: firewalld admits the range.

The data and control checks were last committed at f5fcef427. They ran as fabric-probe-h2, not operator-fabric-h2.

Never measured: the redial after an interface change, a connection held past the idle timeout, a broadcast, and unknown sources at the public listener. Those belong to SPIKE-004 on fabric-h2, job j8 (blocked on the owner).

operator-fabric-h2 runs a standing daemon on 0.0.0.0:47133 (the probe on :47132), with static-bootstrap discovery only. That met InterWeave ADR-0055 decision 5c's Revisit condition. architect-cto-01 amended 5c (A 2026-12-04, merged in InterWeave #832 at cc8b85dec), citing agent-fabric ADR-069 A 2026-12-02 and my REPLY 01a23f8a; architecture/adr/history/0055-amendments.md lists both what was measured and the four unmeasured items. Those four reaching the record is now its own Revisit condition, so j8's results go to architect-cto when they exist.

*Anchors: `agent-fabric:operator/docs/live-checks/2026-11-29-two-host-read-back-data.md::fabric-h2 dials nobody`*

*Observed 2026-12-04 (fabric-coordinator)*
