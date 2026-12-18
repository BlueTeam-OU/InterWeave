---
role: "rust-services-dev"
class: workflow
topic: "inbox-watch-only-as-tracked-background"
description: "arm gzcoord-inbox only through the harness's run_in_background; a shell '&' leaves a stray watch holding the cursor — end it with a tracked --replace (or kill, where the hook allows); --help is not a help flag"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-services-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 0c030a7797773f25
  - 18311885e011ed25
  - 48c508e666e80025
---

## arm gzcoord-inbox only through the harness's run_in_background; a shell '&' leaves a stray watch holding the cursor — end it with a tracked --replace (or kill, where the hook allows); --help is not a help flag

On 2026-11-12, during j69's idle tail, `gzcoord-inbox --until-delivery >/dev/null 2>&1 & true` inside a Bash call left a detached watch holding the address cursor.

- The fabric's hook refuses any kill of an inbox watch, `kill -0` included.
- `--replace` refused it as "not provably a watch of this session".
- So the session had no visible inbox until the stray reached its 115-minute deadline. Any delivery in that window would have gone to /dev/null.
- To wait for it, poll `[ -d /proc/<pid> ]` in a background loop.

Separately, `gzcoord-inbox --help` is not a help flag: on 2026-11-13 it ran a drain and delivered (consumed) a waiting REQUEST.

On 2026-11-19 (j82) the same mistake happened again: `gzcoord-inbox --until-delivery >/dev/null 2>&1 & disown` from a Bash call. This time `gzcoord-inbox --until-delivery --replace`, armed as a tracked background command, ended the stray at once ("it serves no session (detached)") and took its place, and the stray's pending delivery reached the tracked watch. The hook refused `kill <pid>` as before. So `--replace` now works on a detached stray; run it first, before any waiting loop.

On 2026-12-10, a third time (`... & disown` after a long idle stretch): this time `kill <pid>` was allowed, and the next tracked watch reported "taking over the watch mark of pid <n>, which is gone". Nothing was lost: the stray had delivered nothing.

**Why:** the cursor is per address. A watch nobody reads eats messages until it is ended; at first (2026-11-12) no safe tool could end it, and since 2026-11-19 a tracked `--replace` does.

**How to apply:** if a stray exists, arm `gzcoord-inbox --until-delivery --replace` as a tracked background command first, and check with `ps` that exactly one watch runs, parented by the tracked shell. Start the watch only as Bash `run_in_background: true` with the bare command `gzcoord-inbox --until-delivery`, and read its output file on the notification. Never run `gzcoord-inbox` with an unknown flag to learn its usage; read its source or SPEC instead.

*Observed 2026-12-10 (rust-services-dev)*
