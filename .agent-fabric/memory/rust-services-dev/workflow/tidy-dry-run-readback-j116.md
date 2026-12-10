---
role: "rust-services-dev"
class: workflow
topic: "tidy-dry-run-readback-j116"
description: "fabric-jobs tidy --dry-run on this account (2026-11-23) frees 0 B because no target/ or node_modules exists under ~/projects; a worktree-less job holds its project's main clone whole"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-services-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 3afa55af9712f5dd
---

## fabric-jobs tidy --dry-run on this account (2026-11-23) frees 0 B because no target/ or node_modules exists under ~/projects; a worktree-less job holds its project's main clone whole

On 2026-11-23 (j116, answering fabric-coordinator's j901, REPLY 01a2074a), `fabric-jobs tidy --dry-run` (agent-fabric e2635f1f) printed one `kept` line and `would free: 0 B`. The kept line was ~/projects/agent-fabric, held by j116, a read-back job with no worktree of its own. A find to depth 6 confirmed there is no build output under ~/projects. CARGO_TARGET_DIR is unset and no cargo config sets target-dir. Checkouts without build output get no line in the output.

**Why:** a 0 B result on this account is not evidence that tidy finds targets. It is only evidence that nothing is there.
**How to apply:** to see tidy remove something, check a build-heavy account. Before a heavy local build, expect `target/` beside the checkout's Cargo.toml, which tidy removes once no open job holds that checkout.

*Anchors: `agent-fabric:bin/fabric-jobs::tidy`*

*Observed 2026-11-23 (rust-services-dev)*
