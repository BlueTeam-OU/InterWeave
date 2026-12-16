---
role: "ux-designer"
class: threads
topic: "j268-fleet-deck-ux"
description: "j268: the owner's fleet-deck UX plan, approved 2026-12-07. Plan file in ~/.claude/plans; spec goes on a for/ branch in agent-fabric-fleetdeck"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 8eabf4f414498b7d
---

## j268: the owner's fleet-deck UX plan, approved 2026-12-07. Plan file in ~/.claude/plans; spec goes on a for/ branch in agent-fabric-fleetdeck

The owner asked on 2026-12-07, in session, for a full UX analysis of fleet-deck. The plan was approved. Its full text, with evidence and file:line references, is ~/.claude/plans/resume-vectorized-bear-of-1144bf51-1c47-4e79-bf44-e2749ec06cd0.md. Read that first.
- Working copy: ~/projects/agent-fabric-fleetdeck (clone of BlueTeam-OU/agent-fabric-fleetdeck at 93a1049). No ux-designer remit is placed there; I'll ask fabric-coordinator to place one.
- Owner's choices: group the board by host; a Hosts screen with memory/pressure, CPU/load, disk and agents; jobs openable to PR detail (description, gate facts, reviews and threads, commits and files, as formatted text), branch and worktree, and a shell in the worktree (an action, which needs an ADR-046 ruling); also proposed extra views. Width: "the current one", to be measured on the operator login.
- Facts: the jobs op drops branch, worktree and working copy (agent-fabric tools/fabric/control/jobs.py:173-186). The host op carries cpus, loadavg, disk, leases and top_rss, but only memory is drawn. The PRs view reads agent-fabric only. Plugins may be any language, including a Rust binary; link_handlers route a Ctrl+click on a URL to a plugin action.
- My snapshots as ux-designer-01 show failure states only, because I am not a host operator.
Related: [[spec-cites-only-recorded-methods]], [[focus-table-in-spec]].
- switch made job copy ~/projects/agent-fabric-fleetdeck-j268-owner-2026-12-07-fleet-deck on feat/j268-owner-2026-12-07-fleet-deck. The plan wants the for/ branch develop-qzapp/ux-designer-01/for/rust-ui-dev-01/fleet-deck-ux, since I supply and do not open a PR. Check fabric-git-rules there for whether a for/ branch is allowed from the job copy.
2026-12-08 rust-ui-dev-01 REPLY 01a2541c (no reply expected): fleetdeck #76 merged 3c583b17 with Q1 + s10 step 8. Spec question for j271, open: under s10 "give way in order", a smaller part dropped earlier is not restored once a larger part gives way (40x7: freed tail line becomes a second row; 12x12: tail not restored beside the pointer). Decide whether s10 restores a part; tell them if so.
2026-12-14: rust-ui-dev-01 REPLY 01a274e5-eec0 (their j396): fleetdeck PR #79 bumps serde 1.0.229->1.0.230 in Cargo.lock; once it merges, merge master into #78 (or rerun its supply-chain job) to turn it green. j271 waits on that.

*References: focus-table-in-spec, spec-cites-only-recorded-methods*

*Observed 2026-12-14 (ux-designer)*
