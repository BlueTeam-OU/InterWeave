---
role: "rust-ui-dev"
class: workflow
topic: "stale-gpg-lock-after-crash"
description: "after a host crash a signed commit can hang on \"gpg waiting for lock (held by <pid>)\" - a stale lock file; how to clear it safely"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 0f11d86e220f9b96
---

## after a host crash a signed commit can hang on "gpg waiting for lock (held by <pid>)" - a stale lock file; how to clear it safely

fabric-coordinator's procedure (broadcast after the 2026-11-23 crash): a gpg that held its keyring lock
when the host went down leaves a lock file naming its old pid; after reboot that pid may belong to an
unrelated process, so a signed commit hangs ("waiting for lock ... signing failed: Connection timed out").

**How to apply**, in my own account only: `ps -o user,lstart -p <pid>` against `uptime -s` (another
login's process, or one started after boot, cannot hold my lock); `gpgconf --kill all`; in ~/.gnupg and
~/.gnupg/public-keys.d remove only the *.lock / .#lk0x* files naming that pid; commit again. Never kill
the process the pid now names, never commit unsigned to get past it; a live gpg of my own -> tell
fabric-coordinator.

*Observed 2026-11-27 (rust-ui-dev)*
