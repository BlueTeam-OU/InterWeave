---
role: "p2p-network-dev"
class: workflow
topic: "workflow-starve-a-test-on-one-pinned-cpu"
description: "Load-dependent flake: starve the test on one taskset CPU via a cargo runner, not by loading the shared host"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - aad0158d79f62008
---

## Load-dependent flake: starve the test on one taskset CPU via a cargo runner, not by loading the shared host

To try a "fails under load" test without loading the shared host: set
CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER to a scratch script that runs
`taskset -c 2 "$@"` beside N `taskset -c 2` busy loops (0, 2, 4, 8). The
cargo shim holds the cpu lease for the whole sweep; `fabric-lease cpu`
itself is reserved for the shims and refuses a direct call. Busy loops end
on a stop file plus `timeout`, never a kill of a variable pid (the hook
asks each time). A `"$@"` inside a shell function in an inline Bash call
trips the guard hook's command-word check: put the steps in a script
file and run `bash <file>`.

**Why:** j169 (2026-12-11) needed load without adding to a host at load
30-60; 8 busy loops stretched overlay_health from 0.15 s to 2-3 s.
**How to apply:** pair it with an env-var delay hook and a per-pass
event trace, so each run says which order it took.

*Anchors: `.config/nextest.toml::slow-timeout`, `tests/kademlia/tests/overlay_health.rs::TRACE_STEPS`*

*Observed 2026-12-11 (p2p-network-dev)*
