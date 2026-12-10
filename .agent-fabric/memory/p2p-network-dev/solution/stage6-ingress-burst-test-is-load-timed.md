---
role: "p2p-network-dev"
class: solution
topic: "stage6-ingress-burst-test-is-load-timed"
description: "two wall-clock-timed suites flake under a full workspace run on this host — tests/direct-v2 a_peer_cannot_mint_allowance_by_inventing_source_endpoints (burst + 1 vs a refilling bucket, got 34 against 33) and tests/pubsub stage7…"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 4baa3e55611dedf4
  - 5e2641d2ecdc020a
  - 6aa112b2d578d829
  - c8556094145aa5f1
  - f387aedbadc5535b
---

## two wall-clock-timed suites flake under a full workspace run on this host — tests/direct-v2 a_peer_cannot_mint_allowance_by_inventing_source_endpoints (burst + 1 vs a refilling bucket, got 34 against 33) and tests/pubsub stage7 an_actual_loss_outranks_the_zero_mesh_report (timed out waiting for the local overflow report, 2026-09-18) — rerun alone before suspecting the change; a follow-up PR each

Seen 2026-09-18 during PR #89's `cargo xtask ci` on `develop-qzapp` (cargo -j 2, two test threads, a review subagent building beside it): `tests/direct-v2/tests/stage6_ingress_rate_limits.rs:351` — "and bought no MORE than the one bucket's worth, got 34". The assertion is `allowed <= PER_PEER_BURST + 1`; the per-trusted-PeerId bucket is 120/min, burst 32 (ADR-0026 amendment), so the "+ 1" tolerates one refill token — a flood of 64 frames that takes over a second under load earns two. Three reruns alone passed; PR #89's diff on that path is empty.

Also seen 2026-09-18 on PR #90's run: `tests/pubsub/tests/stage7_broadcast_over_the_wire.rs` `an_actual_loss_outranks_the_zero_mesh_report` — "timed out waiting for the local overflow report" under the full workspace run (a review subagent had just finished; two test threads); 3/3 pass alone in 0.26 s; the range touched neither pubsub nor the outbox. `cargo test --workspace` stops at the first failing binary, so a flake early in the run hides the tally — rerun with `--no-fail-fast` to get it.

Third, 2026-10-02 on PR #168's run: `tests/desktop-e2e/tests/daemon.rs:415` `an_admin_shutdowns_grace_reaches_the_runtime` -- "asked: ShuttingDown" under the full run; 3/3 pass alone in 0.8 s; the range touched no daemon or IPC code.

ALSO 2026-10-02: a backgrounded `cargo xtask ci ...; echo ci=$?` reports the ECHO's exit to the task notification ("exit code 0") while the log said `ci=1`. Read the `ci=` line or the log's last line, never the notification's code -- or end the command with `exit $rc`.

**Why:** the test measures a rate limit with wall time it does not control. The right fix is a tolerance derived from the elapsed time of the flood (`burst + ceil(elapsed_s × 2)`) or a paused tokio clock, with the reason written at the assertion — not a wider constant.

**How to apply:** if it fails in a full workspace run, rerun the suite alone before suspecting the change; fix it as its own small PR in `tests/direct-v2` (mine — the workspace), citing this memory.

2026-10-07, #215 at 6b0ee197: a fourth suite flaked under a full `cargo xtask ci` run. `tools/ci/test_with_display.sh`'s self-test failed 3 assertions there (fusermount fallback, rm --one-file-system, umount fallback). Rerun alone, it passed every assertion, and GitHub's `tool self-tests` passed on the same head. #215 touches nothing under tools/.

2026-10-26, #460 at 2cb153d9 (load average ~110): a fifth case, same file. `stage6_ingress_rate_limits.rs:498` `the_global_bucket_bounds_peers_that_are_each_within_their_own` -- "the shared bucket must cut the aggregate well below 512; 385 were accepted", against a ceiling of 384 (`attempted * 3 / 4`). The global bucket refills at 20/s, so a flood that takes more than about 6.4 s crosses the ceiling. Two reruns alone passed (7.7 s and 4.2 s). #460 touched no rate-limit code. The same elapsed-time tolerance would fix it.

2026-11-22, j185 at 8ee49d20b (workspace run, desktop-e2e excluded): the same global-bucket case failed a SECOND way -- "a refusal under flood is Overloaded, got PeerUnreachable" (`assert_only_overloaded`, line 340) -- 1 of 3 reruns of the suite at two threads, 2/2 alone at one thread. A send timing out under load is answered PeerUnreachable, so the strict "only Overloaded" check is load-timed too. And `tests/automated-client/tests/two_hosts.rs` `a_send_to_a_learned_address_that_is_routed_reconnects_the_pair` failed at :258 "connected by A's entry within 30s": A's dial landed 13 ms before B logged serving, and the 30 s peer backoff equals the patience; 2/2 alone. j185 changed neither mechanism.

*Observed 2026-09-17 (p2p-network-dev)*
