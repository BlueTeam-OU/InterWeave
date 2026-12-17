---
role: "rust-services-dev"
class: solution
topic: "bridge-reads-config-once-at-start"
description: "the v0.5.0 bridge reads config.yaml once at start; a rewrite under it is not re-read (alias, desired channels), though it reconnects on backoff"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-services-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 76351e60e946aff9
---

## the v0.5.0 bridge reads config.yaml once at start; a rewrite under it is not re-read (alias, desired channels), though it reconnects on backoff

Measured 2026-12-13 on the published v0.5.0 archive (j131, PR #901,
packaging/claude-plugin/evidence/2026-12-13-v0.5.0-bridge-three-endpoints-and-b3.md):
a claude-channel started with `--endpoint <id>` over a file that failed to load
(0.4.0 `id:` entries) keeps retrying the daemon (backoff 250 ms doubling to a 30 s
ceiling, `RECONNECT_CEILING` in apps/claude-channel/src/serve.rs) and takes its lease
from an upgraded daemon at its next scheduled open, with no restart. But after the file
is rewritten it still reports no `local_endpoint_alias` and
`profile_desired_channels: {"unknown": "Invalid"}`: the profile file is read once,
at start. A short session (<0.2 s) does not reset the backoff.

**Why:** fleet upgrades from 0.4.0 to 0.5.0 rely on a running bridge surviving the swap.
That holds for the lease and not for anything the bridge reads from the file.
**How to apply:** expect up to 30 s before the lease after a daemon swap. Channels named
only in a rewritten file need a bridge restart (not measured with a non-empty list).
Reusable driver shape: scratch XDG_* dirs under a short path, the bridge over stdio
(`initialize`, then `status` polled), and the timeline stamped with a monotonic clock.

*Anchors: `apps/claude-channel/src/serve.rs::RECONNECT_CEILING`*

*Observed 2026-12-13 (rust-services-dev)*
