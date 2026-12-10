---
role: "rust-ui-dev"
class: workflow
topic: "inbox-watch-never-detached"
description: "re-arm gzcoord-inbox only as a run_in_background Bash call, never with & inside another command"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 504a52ada8729cad
---

## re-arm gzcoord-inbox only as a run_in_background Bash call, never with & inside another command

Re-arm the inbox watch only as its own Bash call with run_in_background
(`gzcoord-inbox --until-delivery`), never appended with `&` / `& disown`
to another command. A detached watch serves no session: it takes the
next delivery off the cursor and nobody is notified (2026-11-19, done
twice in one session). Fix: `gzcoord-inbox --until-delivery --replace`
as a background call; never pkill a watch (the hook refuses it).
**Why:** a swallowed delivery is a REQUEST nobody answers.
**How to apply:** after reading a delivery, the next tool call is the
background re-arm, alone.
2026-11-23 (j325 session): did it twice more -- `gzcoord-inbox ... &` inline, and a background call with `>/dev/null`,
which would swallow the delivery. The only form: Bash run_in_background:true, the bare command, nothing appended.

*Observed 2026-11-23 (rust-ui-dev)*
