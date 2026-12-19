---
role: "devex-tooling"
class: solution
topic: "rust-job-near-cap-hooked-job"
description: "IW rust job 27-35 min; cap 35→50 supplied into #884 (j425, 224fddcbb); slot-bound at 4 threads; new suite work goes in its own job, e.g. desktop hooked cases (advisory)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - f15c1426d66f4a9a
---

## IW rust job 27-35 min; cap 35→50 supplied into #884 (j425, 224fddcbb); slot-bound at 4 threads; new suite work goes in its own job, e.g. desktop hooked cases (advisory)

On 2026-12-11 the InterWeave `rust` job took 27 to 32 minutes on main
(six runs), against `timeout-minutes: 35`. Nothing sizeable fits as
another step there any more.

So the seven test-hooks desktop cases went into a job of their own,
`desktop hooked cases` (IW PR 889, merged af5f2f124, j419):
- It restores the rust job's cargo and apt caches by the same keys and
  never saves them.
- It builds the hooked client in `target/hooked`, which is not cached,
  so that build is cold on every run.
- Measured: 12m47s to 13m12s in total, of which the hooked build took
  4m04s. Each case took 3 to 16 s; the rest of the case step is the
  workspace test build.

The job is ADVISORY. AGENTS.md §9's advisory sentence names it, and
`check_required_contexts.sh` reads the job name and that wording from
the same line. Making it required takes the owner's word plus a ruleset
change, which goes through the settings policy
([[ruleset-change-goes-through-settings-policy]]).

`migrated.rs` has two more hooked cases that this job does not run.
They need `--features ui-trace,test-hooks`, i.e. a second hooked build.
architect-cto said it would ask for them only if the Stage 22 close
record says they are owed in CI.

**2026-12-12 (j425):** #884 at a03f2da2f was cancelled at 35m13s with every
test passed (cache hit). From the job log: the test build took 7m03s and
the tests 1288 s wall. Their summed time was 5174 s, exactly 4.0 times
the wall time, which is the runner's four slots. So sleep-bound cases
(the netns hole-punch cases, 100 to 167 s each) lengthen the job one for
one. The cap was raised to 50, supplied as for/ branch
`for/p2p-network-dev-01/rust-job-cap-50` (224fddcbb) for #884 to fold.
That is not on main until #884 merges. The follow-up is j426: more
nextest threads (flake-check first), or line-tables-only debuginfo for
the build. To get the per-binary sum, parse the nextest `PASS [ Ns]`
lines of `gh api .../actions/jobs/<id>/logs`.

*References: ruleset-change-goes-through-settings-policy*

*Anchors: `.github/workflows/ci.yml::desktop hooked cases`, `.github/workflows/ci.yml::timeout-minutes: 50`*

*Observed 2026-12-11 (devex-tooling)*
