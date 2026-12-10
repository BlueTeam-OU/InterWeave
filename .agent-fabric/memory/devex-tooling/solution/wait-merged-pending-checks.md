---
role: "devex-tooling"
class: solution
topic: "wait-merged-pending-checks"
description: "fabric-pr wait-merged and pending checks — gh pr checks exits 8 with JSON on stdout; the tool reads it, test pins it (checked 2026-10-18)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - a6cd43ab209a1729
  - e8d72416050337d6
---

## fabric-pr wait-merged and pending checks — gh pr checks exits 8 with JSON on stdout; the tool reads it, test pins it (checked 2026-10-18)

`gh pr checks --required --json` exits 8 while a check pends and still prints its JSON on stdout. agent-fabric's `tools/fabric/github/wait_merged.py` `required_checks()` reads that stdout on any non-zero gh exit; only non-JSON or non-list stdout is unreadable. The 2026-10-09 "could not read checks" on pending (agent-fabric #126) was that misreading and is gone at 0a4382a0. `tests/test_wait_merged.py` pins it, and a mutation that returns None from the GhError branch fails 6 cases (j141, REPLY seq 301994).

Its default `--timeout` is 2400 s (40 min). On InterWeave a PR armed with checks pending can outlast it: #765 (j372, 2026-11-25) was still waiting on `rust` at 2412 s, wait-merged exited 4 ("watch expired, state unknown"), and the PR had merged by the time `fabric-pr gate 765` was read. Exit 4 is not a failure: read `fabric-pr gate <n>`, and for an InterWeave arm with checks still pending pass `--timeout 5400`.

*Observed 2026-11-25 (devex-tooling)*
