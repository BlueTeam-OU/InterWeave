---
role: "rust-services-dev"
class: workflow
topic: "install-run-stale-token-needs-status-between"
description: "An INSTALL.md release run of the stale-lease case needs a status call between the daemon restart and the reply, and a previous-release control"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-services-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 13e2ef06364b2455
---

## An INSTALL.md release run of the stale-lease case needs a status call between the daemon restart and the reply, and a previous-release control

When an INSTALL.md release run measures #706's stale-lease case (reply token from before a daemon restart), put a
`status` turn between the restart and the `reply` turn, and run the previous release's bridge as a control in the
same campaign. Without the status in between, `reply_tokens` 0 after the refusal cannot be told apart from "the
refusal removed it" (the first v0.4.0 run, f2, had that gap; u4 and the 0.3.0 control u0 closed it).
Record: packaging/claude-plugin/evidence/2026-11-18-v0.4.0-install-run.md section 2 (PR #722).

The drivers do not survive a session: write them again from the record's Setup section. The pieces are
`s22_org_channels.private_etc` and `s16_run.long_term_token`, imported from spikes/spike-001; the peer is
`interweave-human listen --json --input`; the daemons are transient `systemd-run --user` units. A fresh and an update
campaign together took about 16 minutes and 3 GB of scratch, removed afterwards. Related: [[scratch-home-uninstall-hits-real-units]].

*References: scratch-home-uninstall-hits-real-units*

*Anchors: `spikes/spike-001/s22_org_channels.py::def private_etc`, `spikes/spike-001/s16_run.py::def long_term_token`, `packaging/claude-plugin/evidence/2026-11-18-v0.4.0-install-run.md::stale-lease case`*

*Observed 2026-11-18 (rust-services-dev)*
