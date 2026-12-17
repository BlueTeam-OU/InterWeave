---
role: "devex-tooling"
class: solution
topic: "deny-outage-match-fetch-line"
description: "classifying cargo-deny output as outage vs violation — match its fetch log line, never loose words; diagnostics print paths"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - a29734ce3e189a4b
---

## classifying cargo-deny output as outage vs violation — match its fetch log line, never loose words; diagnostics print paths

cargo-deny 0.20.2 prints `[ERROR] failed to fetch advisory database <url> with cli: ...`
for both an unresolvable host and a refused connection (measured 2026-12-13 with
`db-urls` at an `.invalid` host and `localhost:9`, empty `db-path`). Every licence/ban
diagnostic prints a source path (`┌─ <CARGO_HOME>/registry/src/…` or the policy file),
so a bare-word pattern ("network") matched a login's home path and turned every
violation into exit 2 on p2p-network-* accounts. Fixed in IW
tools/checks/check_dependencies.sh, commit 68c8bee83 (j435, PR 893); the self-test
plants the words in the policy file's path, since a `license-not-encountered`
diagnostic points into the config file. `.invalid` + empty db-path is a fetch
failure that behaves the same offline and on a runner.

**Colour (j426, PR 893 ac514e815):** with CARGO_TERM_COLOR=always cargo-deny
0.20.2 prints `[\e[31mERROR\e[0m]`, so the `[ERROR]` match missed the outage
(exit 1). The guard now passes `--color never`; the self-test's outage case
runs coloured. Any guard matching a tool's log level: turn its colour off.

*Anchors: `tools/checks/check_dependencies.sh::failed to fetch advisory database`*

*Observed 2026-12-13 (devex-tooling)*
