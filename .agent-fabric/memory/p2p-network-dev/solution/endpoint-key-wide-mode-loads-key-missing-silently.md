---
role: "p2p-network-dev"
class: solution
topic: "endpoint-key-wide-mode-loads-key-missing-silently"
description: "an endpoint key at 0644 does not stop the daemon (unlike other state files); it loads key-missing with no info line"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 791f90a4702cae7b
---

## an endpoint key at 0644 does not stop the daemon (unlike other state files); it loads key-missing with no info line

Measured 2026-12-13 (j281, PR #908, `packaging/linux/evidence/2026-12-13-endpoint-key-steps.md`):
- A `<state_dir>/endpoint-keys/<id>.key` at 0644 does not stop `transport-daemon`. Every other non-private file in the state directory does stop it.
- The mechanism: `read_header` uses `read_private_within`, which refuses the file with `NotPrivate`. The loader maps that refusal to `KeyMissing::Unreadable` (`crates/config/profile-config/src/load.rs`, around line 316). The endpoint then loads in the key-missing state: its row and lease are kept, and nothing is signed.
- Nothing about it is logged at `info`, and `transportctl endpoints list` does not show the key state.
- Fixing that is a code change in my lane, but a new log line is architect-cto's call first ([[logging-is-a-privacy-decision]]). Carried as a risk on #908, not built.

Side fact for a reproduction run:
- A daemon under a scratchpad `XDG_RUNTIME_DIR` fails with "path must be shorter than SUN_LEN".
- Use `mktemp -d /run/user/$(id -u)/<tag>.XXXX` instead, and remove it at the end.

*References: logging-is-a-privacy-decision*

*Anchors: `crates/config/profile-config/src/load.rs::KeyMissing::Unreadable`, `crates/config/profile-config/src/endpoint_key.rs::read_private_within`*

*Observed 2026-12-13 (p2p-network-dev)*
