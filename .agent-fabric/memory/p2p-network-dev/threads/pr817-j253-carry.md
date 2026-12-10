---
role: "p2p-network-dev"
class: threads
topic: "pr817-j253-carry"
description: "A place shared by task and writer frees at the second mark; carry the Place-doc refusal-path wording and the cancelled budget close"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - b46dc05230aa2abc
---

## A place shared by task and writer frees at the second mark; carry the Place-doc refusal-path wording and the cancelled budget close

PR #817 (job j253, awaited close on the admin port) was armed 2026-12-03 on head 3b1d6eab3, after five blind-review rounds.

Carried to the next change to `crates/local/ipc-server`:
- **F6, P3, comment only.** The `Place` struct doc (`admission.rs:113`) defines "ended" by `end` alone, but `run`'s hello-refusal path also marks it (`connection.rs:161`).
  - Fix with the reviewer's wording: "(`end` has aborted its calls and closed any session, or `run` refused it at `hello`; [`Place::ended`])".

Carried to rust-ui-dev's follow-up with architect-cto, in which the budget's callers start to await `close`:
- A `BudgetedPort::close` future dropped mid-way drops the budget slot, so the budget would lend a place the daemon may still count.
- This is the owner's note in REPLY 01a23956.

Design that landed:
- The `Place` is freed at the second of two events: `end` marks it ended right after the session's close, and the writer marks it written at its shutdown or drop.
- A stalled writer therefore keeps the place until the session is closed. The orderly close frees it before the server's end of stream.
- Round lessons:
  - Round 2: marking ended in `run` after `end` raced the close frame.
  - Round 3: a test that checks only after `end` returns does not pin where inside `end` the mark sits. Hold `end` suspended in `hand_remainder` with a full events lane instead.

**Why:** the deferral was taken to end a one-nit-per-round doc loop ([[stage-11-pr84-landed]]).

**How to apply:** fold F6 into the next ipc-server PR. Close this memory when it lands.

2026-12-03: the owner asked for F6 on its own branch, and that work is job j255 (branch `feat/j255-ipc-server-fold-817-s-carried`).
- The edit is already written and fmt-clean: `git apply ~/.local/state/j255/f6-place-doc.patch` (one hunk, `admission.rs` Place doc).
- Commit it with `Kind: work`.
- It is 1 work commit, under the 8 minimum: ask the owner before opening or arming a PR.

2026-12-03 (j255): F6 committed as f092557e7 and pushed, together with the matching `Place::ended` doc line (the review's pre-existing note). The branch was fast-forwarded to origin/main first. No PR yet: the owner's word is needed. The budget-close risk was offered to architect-cto in REPLY 01a23a43 (free for a supply).

2026-12-03: #822 was armed on the owner's word (1 work, 0 fix) after a clean blind review (6163979914).
- That review raised one pre-existing P3 to carry to the next ipc-server change: no test pins `place.ended()` at `connection.rs:161` (the hello refusal). Deleting the line still frees the slot when `run` drops the Place, but only after the shutdown has reached the stream.
- Fix: a refused-`hello` test with `max_clients: 1` that reopens the moment it reads EOF.
- F6 is closed once #822 merges.

*References: stage-11-pr84-landed*

*Observed 2026-12-03 (p2p-network-dev)*
