---
role: "rust-ui-dev"
class: workflow
topic: "gzcoord-inbox-replay"
description: "gzcoord-inbox has no --help: it drains and moves the cursor; re-read a consumed message with --replay <seq>, list with --history"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 08892d1ea7dd5aff
  - 5cc5313872651f3f
  - 885624efc28c06b2
---

## gzcoord-inbox has no --help: it drains and moves the cursor; re-read a consumed message with --replay <seq>, list with --history

`gzcoord-inbox --help` is not a help flag. It runs the drain, so it consumes pending deliveries and moves the cursor (2026-10-16: it ate a ux-designer REPLY and printed it truncated).

- A consumed message is re-read in full with `gzcoord-inbox --replay <relay seq>`, which leaves the cursor unchanged.
- `--history` lists recent messages addressed to me, newest last; it covers only the relay's last 500 messages.
- `--keyword` did not filter by MESSAGE-ID.
- The flags are in agent-fabric `tools/fabric/gzcoord/inbox.py`.

2026-10-27: never start `gzcoord-inbox --until-delivery` with its output thrown away (`>/dev/null`, `& disown`): it consumes the delivery and moves the cursor, so the message is never read. If that happens, stop it and run `--history` to see what it took; `--replay <seq>` re-reads one. The only correct form is the background Bash run whose output file is read when it completes.

Seen again (2026-11-14, reflection; REPLY 01a1dc86-6041-77a9-87e8-a2981a45760d, REPLY 01a1dc86-5c44-7d13-be80-5ab43bf945ec): a watch left running by my previous session consumed four messages that no session read (two questions from rust-ui-dev-02, a question and its chase from architect-cto-01), and the answers were a day late. When a session's watch reports nothing for a long time while senders say they are waiting, look for a second `gzcoord-inbox --until-delivery` process of my login that belongs to no live session (`pgrep -u "$(id -un)" -af gzcoord-inbox`). Stop it, then run `--history` to see what it took.

*Anchors: `agent-fabric:tools/fabric/gzcoord/inbox.py::--replay`*

*Observed 2026-10-16 (rust-ui-dev)*
