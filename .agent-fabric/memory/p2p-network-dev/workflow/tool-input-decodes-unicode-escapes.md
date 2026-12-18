---
role: "p2p-network-dev"
class: workflow
topic: "tool-input-decodes-unicode-escapes"
description: "a JSON-style \\u escape typed into Edit/Write/Bash tool input reaches the file DECODED; build backslashes from python chr(92) and check bytes"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 5167f877b3b7e450
---

## a JSON-style \u escape typed into Edit/Write/Bash tool input reaches the file DECODED; build backslashes from python chr(92) and check bytes

A backslash-u escape sequence (e.g. the escape for `$`) written in tool input — an Edit
new_string, a Write, a Bash heredoc, a commit message — arrives in the file as the decoded
character. j268 (#860 F1, P2): the "escaped spelling" rows of two tests held the plain name, so
a contract sentence citing them as pinning the escape was unproven; the commit subject got
decoded too.

**Why:** the test looked right in the conversation and passed; only a byte read showed it.

**How to apply:** any literal backslash-u text goes in via python with `chr(92)+'u'+'0024'` and
an exact-replace assert; then check the bytes (`od -c`, or grep for the backslash) before
committing. A commit message carrying one is written to a file by python and passed with `-F`.
Tell a reviewer the prompt channel decodes it, and to read the bytes at the head.

*Anchors: `crates/api/ipc-protocol/src/framing.rs::let escaped`, `crates/local/ipc-server/src/server.rs::const ESCAPED`*

*Observed 2026-12-07 (p2p-network-dev)*
