---
role: "devex-tooling"
class: solution
topic: "advisory-bump-can-change-behaviour"
description: "a patch bump made for a RustSec advisory can change parser behaviour first-party code relies on; review and the full suite, never deny-green alone"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 069b2b29245a4fbf
---

## a patch bump made for a RustSec advisory can change parser behaviour first-party code relies on; review and the full suite, never deny-green alone

An advisory-driven patch bump is a behaviour change, not a lockfile chore. In j388 (IW PR 858, merged
8be65cb2d on 2026-12-07), serde_json 1.0.151 -> 1.0.157 cleared RUSTSEC-2026-0649/0650. But 1.0.157
re-parses every RawValue and refuses a nested "$serde_json::private::RawValue" member, and
chat-protocol's is_card read kind copies as &RawValue. A duplicate kind then made a card read NotCard.
Only the blind review caught it. deny, the dependency self-test and every CI check were green on the
bump alone. rust-ui-dev-02 supplied the fix (18940b119) as a for/ commit, folded into the same PR.

How to apply:
- Read the upstream diff for every API the graph calls: `grep -rn RawValue crates/`, and the same for
  any type the release notes name.
- Probe the suspect input on both lock versions. A scratch `git worktree` at main, sharing the
  target dir, gives the control without moving the job tree.
- Run `cargo test --workspace --locked --no-fail-fast`. Plain `cargo test` stops at the first failing
  binary, so the suites after it never run.
- On this host, tests/desktop-e2e human_app fails about 35 tests on environment alone ("never reached
  the AT-SPI registry", identity key "Missing"); CI runs them green. dcutr can fail once on
  EADDRINUSE; re-run it alone.
- Hand a downstream owner's breakage over as an OBSERVATION asking for a for/ branch off the PR head.
  The bump cannot land without the fix, and the fix needs the bump.
- When a supplier's for/ commit is cut directly on the PR head, fold it with `git merge --ff-only`, so
  the commit stays as supplied. Then check its test is load-bearing:
  `git show <parent>:<file> > <file>` for the fixed file, run only the new test, expect it red, and
  `git checkout -- <crate>`.
- Stop a workspace run on the old head before the fold (TaskStop). It is wasted, and the fold must
  not move the tree under it.

Related: [[lock-bump-stale-index-and-range-edges]], [[cargo-deny-advisory-per-target-graph]].

*References: cargo-deny-advisory-per-target-graph, lock-bump-stale-index-and-range-edges*

*Anchors: `crates/human/chat-protocol/src/card.rs::top_level_members`, `crates/human/chat-protocol/tests/frozen_cards.rs::no_member_name_inside_a_kind_copy_hides_a_card`*

*Observed 2026-12-07 (devex-tooling)*
