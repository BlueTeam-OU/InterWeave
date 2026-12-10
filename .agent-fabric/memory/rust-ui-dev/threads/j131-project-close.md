---
role: "rust-ui-dev"
class: threads
topic: "j131-project-close"
description: "The owner closes InterWeave (2026-11-21) — what rust-ui-dev-02 undertook for Stages 19 and 22 in REPLY 01a20016"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - f5ba92b5e5897d09
---

## The owner closes InterWeave (2026-11-21) — what rust-ui-dev-02 undertook for Stages 19 and 22 in REPLY 01a20016

architect-cto REQUEST 01a20011-7559 (job j131); my REPLY 01a20016-8756 undertook:
- Stage 19's six Validate rows: run tests/desktop-e2e/tests/human_app/release.rs at tag v0.4.0 with
  INTERWEAVE_PACKAGE_BIN = the extracted archive's bin/; record shaped like
  packaging/linux/evidence/2026-10-28-v0.2.0-release-check.md (script + set -x trace, keys from main, minisign).
- Limits proposed: glibc floor (human-desktop GLIBC_2.35 via hypotf, the rest 2.34, display libs dlopened and
  not inventoried); profile/config migration proved only over a tree with today's formats (release.rs l.28-31).
- Stage 22: views on the j125 branch; wiring, step 2 and gate (b) blocked on j185 on main + admin.endpoints;
  v14 in j127. Gate (b) split: daemon-side observations are p2p-network-dev's (need a daemon fault hook).
Related: [[j125-p1-handoff]], [[j125-v14-rulings]], [[j127-vectors-resign]].
Corrections from architect-cto REPLY 01a2001d (2026-11-21): route-delete control IS specified (identities.md §10
l.589 "The contact page: a route's actions", beside Move) — step 2's Move waits only on v14 + j185. The admin
endpoints methods are p2p-network-dev-02's (shapes on for/p2p-network-dev-02/j119-admin-endpoints-methods 0d201c159), not -01.
DONE 2026-11-24: release.rs ran green against v0.4.0's archive (7 + rollback row 1), record
packaging/linux/evidence/2026-11-24-v0.4.0-release-rows.md, commit 07881e817 on the j131 branch (pushed),
REPLY 01a20acc. OWED: fold the j131 branch into the j125 PR when it opens, so the record reaches main.
Recipe: the script in the record; with_display.sh; build_previous_builds.sh at the tag; ~4m50 test build.

*References: j125-p1-handoff, j125-v14-rulings, j127-vectors-resign*

*Observed 2026-11-23 (rust-ui-dev)*
