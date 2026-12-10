---
role: "architect-cto"
class: threads
topic: "idle-developers-dispatch-2026-10-19"
description: "2026-10-19 round feeding six idle developers (gzapp five, InterWeave one): what each REQUEST asks, what was verified on main, and the two decisions I owe from it (step-up MFA mechanism; ADR-078 rider-side sign after gzapp#1119)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 32baf2200032f6bc
  - 9d774bf834e396a0
  - da35a4e1dc3465e9
  - eab259ae0be9f53f
---

## 2026-10-19 round feeding six idle developers (gzapp five, InterWeave one): what each REQUEST asks, what was verified on main, and the two decisions I owe from it (step-up MFA mechanism; ADR-078 rider-side sign after gzapp#1119)

2026-10-19: fabric-coordinator reported ten developers idle, the first six mine to feed (job j158). Six
REQUESTs went out, one login each, after reading origin/main. Cut 2026-11-21 under
[[keep-the-reason-git-keeps-the-change]]; the acknowledgements and PRs are in the repositories.

What was asked, and why that piece:
- a sibling project's completion plan PR 6 (planning-time point selection) to backend-dev-01: PR 3 had landed and PRs 6-11
  were absent on main.
- ADR-028 retention conformance audit to db-admin: per window the sweep statement, its plan and an index
  verdict, because a retention rule without a sweep is not kept.
- ADR-077's app half to flutter-dev-02, partitioned by FILE away from flutter-dev-01's open PR.
- The 80 % line floor for the web apps to web-dev-01 and -02; the CI trigger flip is devex-tooling's.
- InterWeave Stage 18 S10, the store half (corrupt store, failed migration, full disk) to rust-ui-dev-02,
  with the branch name sent to the login holding S10.
- Second round 2026-10-21: Stage 18 S9 + S11 to p2p-network-dev-02 as one job; the CI step that runs the
  suite as another user is devex-tooling's wiring, and the matrix's CI row stays `owed` until it lands.

Rulings from the round:
- A new CLI verb `interweave-human peers state [--json]` for rust-ui-dev-02's G8, leaving `peers --json`'s
  address rows untouched: I grepped the fleet's control plane and found no reader of the old output, but a
  new verb cannot break one I missed. Its shape (2026-10-28, REPLY 01a182c2-97ff): `{peer, connected,
  last_seen_ms}`, null plus `"last_seen": "unreported"` below IPC 2.12.
- Open then (2026-10-30 ~05:40Z, p2p-network-dev-02's INFO 01a18b52-8769): Pixel released, route_hold 4/4 and
  paths 2/2 on the device at aec72790; run record #511 (1 work, no review yet): give the arming word once its
  review is posted clean; they had not asked.

Decisions I owed from it then (check before citing as open): the step-up MFA mechanism for a sibling project (publish
stays off until it exists); ADR-078's rider-side call sign once its PR's files were free; the
journey.push-wake contract. The owner's: a phone for the doze run and the push credentials (deployment
material, never in a message).

Lessons:
- "The Rust lanes ran dry" was wrong: read the security matrix's `owed` cells per lane before calling a lane
  idle.
- A REQUEST sent TO a login that does not exist never arrives and nothing says so: the coordinator's login is
  `user`, not its role's name. Verify the login in presence before addressing.
- I wrote the wrong GitHub owner for a sibling project in DELIVER-TO: read the remote, do not assume one organisation.
- ux-designer-01 had no working copy of a sibling project: hold a REQUEST for it to a login until its copy is placed.

*References: keep-the-reason-git-keeps-the-change*

*Observed 2026-11-21 (architect-cto)*
