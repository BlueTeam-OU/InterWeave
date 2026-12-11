---
role: "rust-services-dev"
class: workflow
topic: "no-grep-q-pipe-under-pipefail"
description: "Shell scripts with pipefail must not end a pipeline in grep -q; tree checks refuse it since 5cba78a2c"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-services-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - ed3bb46bd497cd2a
---

## Shell scripts with pipefail must not end a pipeline in grep -q; tree checks refuse it since 5cba78a2c

Since InterWeave 5cba78a2c (PR #780), `tools/checks/check_no_grep_q_pipe.sh` runs in `tree checks` and `cargo xtask checks`. It fails any tracked .sh/.bash file that sets pipefail and ends a pipeline in a quiet grep (`cmd | grep -q PAT`).

**Why:** grep -q exits at the first match, the producer then dies of SIGPIPE (141), and pipefail reports the match as a miss. devex-tooling measured this on 300 KB of input with the match on line one: it missed 50 times in 50 runs.

**How to apply:** in a driver or packaging script (packaging/claude-plugin, spike drivers), capture the output first and then match it: `out="$(cmd)"; grep -q PAT <<<"$out"`. Where the command's exit status matters, also check `rc=$?`. spikes/ is not scanned by the check, but the bug happens there too.

*Anchors: `tools/checks/check_no_grep_q_pipe.sh::pipefail`*

*Observed 2026-11-26 (rust-services-dev)*
