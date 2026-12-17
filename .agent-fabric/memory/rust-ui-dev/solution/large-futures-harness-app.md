---
role: "rust-ui-dev"
class: solution
topic: "large-futures-harness-app"
description: "A field added to app-core ModelSide or FacadeSide can push a desktop-e2e harness future past clippy's 16 KiB large_futures line; box the harness constructor once"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 9b2bf868edcd1138
---

## A field added to app-core ModelSide or FacadeSide can push a desktop-e2e harness future past clippy's 16 KiB large_futures line; box the harness constructor once

On 2026-12-13 (#898), two 24-byte Vec fields added for the set-aside cards (one each on `ModelSide` and `FacadeSide`) took the future of `App::on` in `tests/desktop-e2e/tests/human_app/superseded.rs` to 16416 bytes. That is over clippy's `large_futures` line, so `-D warnings` failed at all 14 `App::on(&world).await` callers. `cargo test` stayed green, so only clippy --workspace --all-targets catches this.

The fix was made once, in the constructor: `fn on(world) -> Pin<Box<impl Future<Output = Self> + '_>>` returning `Box::pin(async move { … })`. That covers every caller and the next field. (Commit 03a333986. The harness's `world.rs` already Box::pins its client calls for the same reason.)

**How to apply:** after adding a field to either app-core half, run workspace clippy with all targets before the PR, not only the crate's own clippy.

*Observed 2026-12-13 (rust-ui-dev)*
