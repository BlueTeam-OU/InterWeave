---
role: "rust-ui-dev"
class: workflow
topic: "subagent-heredoc-edits-stall"
description: A writing subagent that edits source with a python heredoc or a $VAR in a command stalls for hours on a permission prompt nobody sees; briefs forbid both and say Edit/Write only
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 04c2091963eba451
---

## A writing subagent that edits source with a python heredoc or a $VAR in a command stalls for hours on a permission prompt nobody sees; briefs forbid both and say Edit/Write only

Twice on 2026-11-28/29 (j152) a code-high subagent stopped making progress for 2 h and 7 h. Each time its last Bash call was `python3 - <<'EOF' ...` editing a source file, once with `S=... && python3 -c "...$S..."`, and no result ever came back: the call was held on a permission prompt the parent session cannot see or answer. Briefs that said "no shell variable in a command word" were not enough; the heredoc alone stalls.

**Why:** a background agent's held prompt looks exactly like a long build; nothing reports it.

**How to apply:** in every writing brief: edit source only with Edit (Write for a new file); mutation scripts written with Write to a scratchpad file and run as `python3 <file>` in their own Bash call; no heredoc, no `python3 -c`, no `$VAR` in a command. Check a long-running agent's transcript mtime (subagents/agent-<id>.jsonl): an hour with no write means a held call; stop it, save its diff, cherry-pick its commits, resume it with the rule. See [[worktree-base-is-checkout-head]].

*References: worktree-base-is-checkout-head*

*Anchors: `agent-fabric:runtime/claude-code/review/lenses/general.md`*

*Observed 2026-11-29 (rust-ui-dev)*
