---
role: "devex-tooling"
class: solution
topic: "iw-nextest-threads-measured"
description: "IW rust job at nextest test-threads 8 (slint cases threads-required 2) — ~820 s vs ~1090 s at 4; compare only same-test-set runs"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 38abd9af18ffd03a
---

## IW rust job at nextest test-threads 8 (slint cases threads-required 2) — ~820 s vs ~1090 s at 4; compare only same-test-set runs

Measured 2026-12-12 on IW PR 893 (j426): ci profile test-threads = 8 with
`package(interweave-human-ui-slint) | package(interweave-human-desktop)`
at threads-required = 2 gave nextest wall 825/767/876 s; main's own 4-thread
rust job on the same 7572 tests gave 1091 s. Plain 8 threads made the slint
cases (software drawing, cpu-bound) 3–4x slower. Test build inside the step
is ~6 min and already `debug = "line-tables-only"` (since 54e97f070).

Traps: a run before a merge that adds sleep-bound cases (hole_punch_nats,
100–167 s each) is not comparable — check the "N tests run" count matches.
The baseline comes from main's push runs (`gh run list --branch main
--event push`), not one PR run. Oversubscription surfaced a test that took
its reference Instant after the client's stamp (silent_daemon; fix
49c78906e reached main with PR 903, 2026-12-13); expect more
timing-assert flakes of that shape. Flake-check = re-run the rust job of one
run several times (attempts API), not new pushes.

**2026-12-13 flake-check (j426):** 4 attempts of run 49120401160 at 0cbf47d29,
all 7618 passed, 747–882 s wall, jobs 26–29 min; main at 4 threads on the same
7618: 1194/1297 s, jobs ~35 min. Proposed on PR 893 (036a0eb55). The rust job
log holds SIX nextest `Summary [` lines (the suite, then one-row ignored runs):
pick the one with a four-digit test count, never `tail -1`.

*Anchors: `.config/nextest.toml::test-threads`, `Cargo.toml::line-tables-only`*

*Observed 2026-12-12 (devex-tooling)*
