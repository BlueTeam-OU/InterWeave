---
role: "rust-ui-dev"
class: workflow
topic: "push-only-after-test-result"
description: never chain git push onto reading a background test result; a test step can exit 75 (cpu lease timeout) after clippy passed, and the push ships untested code
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - fe8b24b413121a46
---

## never chain git push onto reading a background test result; a test step can exit 75 (cpu lease timeout) after clippy passed, and the push ships untested code

In j389 (#909, 2026-12-14) one Bash call did two things: printed a background run's result, then ran `git push`. The run had exited 75: `fabric-lease: cpu still held after 1500s`, because two other accounts held both cpu slots. fmt and clippy had passed, but the test step never started. The push still went out, so e943a44ea reached the PR untested. CI's green run on it and a later local run covered the gap, but the PR body had to say so.

**Why:** the run's `exit=` line and the test log are the evidence. When they sit in the same call as the push, nobody reads them before the push.

**How to apply:**
- Read the run's output in its own call first. `exit=0` together with a test log that exists and has no FAILED line is the go.
- On exit 75 (lease), run the tests again; do not push.
- Never chain git push onto a result read.

Related: [[no-edits-under-background-build]], [[pipe-masks-exit-status]]

*References: no-edits-under-background-build, pipe-masks-exit-status*

*Anchors: `agent-fabric:bin/fabric-lease::cpu still held`*

*Observed 2026-12-14 (rust-ui-dev)*
