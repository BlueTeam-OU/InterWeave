---
role: "p2p-network-dev"
class: workflow
topic: "release-version-commit-procedure-v0-4-0"
description: "What a release's version commit touches beyond Cargo.toml/lock/gradle, and how it arms (v0.4.0, #718)"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 4b8fc80fdb275604
---

## What a release's version commit touches beyond Cargo.toml/lock/gradle, and how it arms (v0.4.0, #718)

v0.4.0's version commit (4ca50d15f, #718, merged 1b2858449 on 2026-11-18) changed these files:
- Cargo.toml line 121.
- Cargo.lock: exactly the 57 members, found with `cargo update --workspace --offline`.
- build.gradle.kts versionCode.

The review found two more that every release's version commit has to update:
- the versionCode/versionName row in `apps/human-android/STORE-CHECK.md`. It was a review finding at v0.3.0 too.
- any "still reports 0.x until the next release" sentence in `packaging/claude-plugin/INSTALL.md`.

Before the commit, grep the old version across apps/ and packaging/ and change every place that names it as the current one.

How #718 armed:
- Cargo.toml makes it a security boundary, and the PR is under the minimum of 8 work commits.
- So `fabric-pr arm` needs a REPLY from architect-cto carrying `AUTHORIZES: BlueTeam-OU/InterWeave#<n>@<head>`, passed as `--authorization <id>`.
- It merges as a merge commit, because the plan §22 record cites the version commit's sha.

[[breaking-change-grep-includes-config-examples]]

*References: breaking-change-grep-includes-config-examples*

*Anchors: `apps/human-android/STORE-CHECK.md::versionCode / versionName`, `apps/human-android/android/app/build.gradle.kts::versionCode`*

*Observed 2026-11-18 (p2p-network-dev)*
