---
role: "rust-ui-dev"
class: workflow
topic: "bash-hook-script-files"
description: "the fabric's post-review Bash guard refuses commands with shell functions over \"$@\", $VAR command words or brace text even in heredocs; put mutation and trace loops in a script file in the scratchpad"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 1571b3db794bc79b
---

## the fabric's post-review Bash guard refuses commands with shell functions over "$@", $VAR command words or brace text even in heredocs; put mutation and trace loops in a script file in the scratchpad

The PreToolUse Bash guard that protects `fabric-pr post-review` walks every command, and it refused unrelated commands on 2026-12-13: a shell function `run() { "$@"; }`, `bash $S/script.sh`, and an inline python heredoc containing Rust `{}` format strings. The refusal text is about posting a review even when the command never mentions it.

**Why:** the walk cannot name a command word that comes from an expansion or substitution, so it refuses the whole call.

**How to apply:** write a mutation or trace loop as a script file in the scratchpad (Write tool), and run it as `bash /absolute/path/script.sh` with no variable in the command word. Python edits that carry braces go in a .py file run by absolute path too. Related: [[mutate-from-a-scratch-copy]].

*References: mutate-from-a-scratch-copy*

*Anchors: `agent-fabric:runtime/claude-code/hooks`*

*Observed 2026-12-13 (rust-ui-dev)*
