---
role: "devex-tooling"
class: workflow
topic: "podman-volume-size-and-orphans"
description: Disk cleanup on the fleet host — plain du reads rootless podman volumes as 4K; measure with podman unshare; anonymous postgres volumes pile up from test runs
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - e6b1cb5196075c6a
---

## Disk cleanup on the fleet host — plain du reads rootless podman volumes as 4K; measure with podman unshare; anonymous postgres volumes pile up from test runs

Measured during the post-crash cleanup (j367, 2026-11-23):

- `du -sh <volume mountpoint>` on a rootless podman volume reports 4.0K–12K, because the data is owned by subuids that the login cannot read. To get real sizes, run `podman unshare sh -c 'du -sh <mountpoint>'`. `podman system df` gives the total. Without that, about 1.7G looked like nothing.
- Nine unnamed volumes (64-hex names, no labels) of 116M each had built up between 2026-11-08 and 11-11. They are the postgres data that an image's `VOLUME` declaration leaves behind on each test run that does `run --rm` without `-v`, or that skips `volume rm`. No container used them, so I removed them with `podman volume rm <id>`.
- `podman volume prune` would also have removed the named `gzapp-devex-tooling_*` stack volumes, because no container was running. One of those is the nominatim import (476M, costly to rebuild). Remove unnamed volumes by id only.
- `~/.cargo/registry/src` (1.5G) is safe to delete when no build is running. Cargo re-extracts it from `registry/cache`.
- After the crash, `git fsck --connectivity-only` printed "for commit-graph" lines in gzapp and interweave. `git -c core.commitGraph=false fsck --no-dangling` was clean, and `git commit-graph write --reachable` fixed it.

**Why:** a test run should leave behind nothing it did not find. These volumes were how that rule was being broken, without anyone noticing.
**How to apply:** after any test that starts a postgres or postgis container, count the unnamed volumes (`podman volume ls -q | grep -cE '^[0-9a-f]{64}$'`). Related: [[disk-sweep-traps]], [[fabric-checkout-missing-objects]].

*References: disk-sweep-traps, fabric-checkout-missing-objects*

*Anchors: `gzapp:infra/local/docker-compose.yml::nominatim_data`*

*Observed 2026-11-23 (devex-tooling)*
