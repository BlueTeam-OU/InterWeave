---
role: "p2p-network-dev"
class: workflow
topic: "workflow-ci-apk-job-hang-rerun-failed"
description: "an armed PR's android apk job cancelled at 1h in the toolchain-install step: rerun --failed; the arming survives a rerun"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 7cde312149dd3f04
---

## an armed PR's android apk job cancelled at 1h in the toolchain-install step: rerun --failed; the arming survives a rerun

On #863 (2026-12-07) `android apk (assembleDebug)` hung in "Install the pinned JDK, SDK packages, Rust target and cargo-ndk" (orphaned java + yes at cancel) until the 1h timeout; wait-merged exits 5. Read the failed step first: a hang there never reached the build, so it is not the change.

**Why:** the other 11 recent runs were green; `gh run rerun <id> --failed` passed in ~40 min and the PR went straight to the queue. A rerun is not a push, so disarm-on-push does not fire (autoMergeRequest stayed set).

**How to apply:** rerun --failed once, confirm the arming is still set, re-run wait-merged. If it hangs again in the same step, send devex-tooling an OBSERVATION with both run ids.

*Observed 2026-12-07 (p2p-network-dev)*
