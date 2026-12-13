<!-- SPDX-License-Identifier: Apache-2.0 -->
# Host run: DEPLOYING.md's endpoint-key steps, 2026-12-13

A recorded run of the endpoint-key parts of `packaging/linux/DEPLOYING.md`
steps 2 to 4 as restated for ADR-0067: `endpoint init` in step 2, the
`key:`/`alias:` entry in step 3 and the backup in step 4. The control
beside it is the entry by `id` the guide wrote before. One case checks
the guide's statement on file modes in the state directory for an
endpoint key.

**What it is not.** It is not a run of the whole guide. That run is
[`2026-10-22-deployment-run.md`](2026-10-22-deployment-run.md), and its
`config.yaml` holds the entry by `id` that a current daemon refuses.
There was no systemd unit and no second profile. The daemon ran in the
foreground with a `127.0.0.1` listener on an ephemeral port, under a
scratch `HOME`, XDG roots and `XDG_RUNTIME_DIR`. It was a debug build,
not the v0.5.0 archive. The bridge claiming the row was not run.

- Commit: `transport-daemon` and `transportctl` were debug builds of
  `37786a50b` (the run's branch head). That head differs from
  `origin/main` `2a8730504` only in `packaging/linux/DEPLOYING.md`.
  Built with `cargo build --locked`, `rustc 1.99.1`.
- Host: Fedora, run as the deploying account.

## The script

`$1` is a scratch directory. The account's real `/run/user/<uid>` holds
the runtime directory, because a socket path under a long scratch path
exceeds `SUN_LEN`.

```sh
#!/bin/bash
set -u
B=$PWD/target/debug
R=$(mktemp -d "$1/run.XXXX"); export HOME=$R/home XDG_CONFIG_HOME=$R/home/.config XDG_DATA_HOME=$R/home/.local/share XDG_STATE_HOME=$R/home/.local/state XDG_CACHE_HOME=$R/home/.cache XDG_RUNTIME_DIR=$(mktemp -d /run/user/$(id -u)/j281.XXXX)
mkdir -p -m 0700 $HOME $XDG_RUNTIME_DIR
P=dep
$B/transportctl --profile $P identity init || exit 1
OUT=$($B/transportctl --profile $P endpoint init --alias claude) || { echo "init failed"; exit 1; }
echo "$OUT"
ID=$(echo "$OUT" | head -1)
ls -la $XDG_STATE_HOME/interweave/profiles/$P/endpoint-keys/
C=$XDG_CONFIG_HOME/interweave/profiles/$P; mkdir -p -m 0700 $XDG_CONFIG_HOME $XDG_CONFIG_HOME/interweave $XDG_CONFIG_HOME/interweave/profiles $C
write() { cat > $C/config.yaml <<Y
schema_version: 2
profile: { name: $P }
trust:
  policy: static-allowlist
  allowed_peers: []
endpoints:
  default_direct_endpoint: claude
  entries:
$1
channels: { desired: [] }
discovery:
  providers:
    - type: static-bootstrap
      enabled: true
      priority: 5
      config:
        peers: []
transport: { listen: { addresses: ["/ip4/127.0.0.1/tcp/0"] } }
observability: { log_level: info }
Y
chmod 0600 $C/config.yaml; }
try() {
  $B/transport-daemon --profile $P > $R/d.log 2>&1 & D=$!
  for i in $(seq 1 40); do $B/transportctl --profile $P endpoints list > $R/e.out 2>&1 && break; kill -0 $D 2>/dev/null || break; sleep 0.25; done
  kill -0 $D 2>/dev/null && { echo "daemon up"; cat $R/e.out; kill $D; wait $D; } || { echo "daemon exited:"; tail -5 $R/d.log; }
}
echo "== control: old entry by id"
write "    - { id: claude, enabled: true, advertise: false, allowed_client_kinds: [claude-channel] }"; try
echo "== new entry"
write "    - key: $ID.key   # the id endpoint init printed
      alias: claude
      enabled: true
      advertise: false
      allowed_client_kinds: [claude-channel]"; try
echo "== key file at 0644"
chmod 0644 $XDG_STATE_HOME/interweave/profiles/$P/endpoint-keys/$ID.key; try; grep -v 'SIGTERM\|stopping\|stopped' $R/d.log
chmod 0600 $XDG_STATE_HOME/interweave/profiles/$P/endpoint-keys/$ID.key
echo "== backup"
printf '' | $B/transportctl --profile $P identity backup --to-file $R/rec 2>&1 | tail -2
rm -rf "${R:?}" "${XDG_RUNTIME_DIR:?}"
```

## The output

Exit 0. The scratch root is shown as `$R` and the runtime directory as
`$XDG_RUNTIME_DIR`. The `ls -la` listing is cut to the key file's mode
and size, because it names the account.

```text
12D3KooWLcn422yoEPGubPEFStGFjTRnSvFHinqGTUoUastewoi8
transportctl: the key for 'claude' is 12D3KooWGMMfzxUh979xA5WQFPbgUPw1QaLcvNuZzR6i4mMSv8wp; publishing it as $R/home/.local/state/interweave/profiles/dep/endpoint-keys/12D3KooWGMMfzxUh979xA5WQFPbgUPw1QaLcvNuZzR6i4mMSv8wp.key
12D3KooWGMMfzxUh979xA5WQFPbgUPw1QaLcvNuZzR6i4mMSv8wp
key: 12D3KooWGMMfzxUh979xA5WQFPbgUPw1QaLcvNuZzR6i4mMSv8wp.key
alias: claude
-rw------- 164 12D3KooWGMMfzxUh979xA5WQFPbgUPw1QaLcvNuZzR6i4mMSv8wp.key
== control: old entry by id
daemon exited:
transport-daemon: the profile $R/home/.config/interweave/profiles/dep/config.yaml: the profile breaks 1 rule(s): EndpointIdNotDerived: the endpoint entry `id: claude` carries the retired `id` member; run `transportctl endpoint init --profile dep --alias claude`, then write the entry as `key: <the EndpointId it prints>.key` with `alias: claude`;
== new entry
daemon up
12D3KooWGMMfzxUh979xA5WQFPbgUPw1QaLcvNuZzR6i4mMSv8wp  claude  enabled, default
== key file at 0644
daemon up
12D3KooWGMMfzxUh979xA5WQFPbgUPw1QaLcvNuZzR6i4mMSv8wp  claude  enabled, default
2026-12-13T16:05:54.753499Z  INFO transport_daemon::daemon: starting profile="dep" peer="12D3KooWLcn422yoEPGubPEFStGFjTRnSvFHinqGTUoUastewoi8"
2026-12-13T16:05:54.785247Z  INFO transport_daemon::daemon: serving data=$XDG_RUNTIME_DIR/interweave/dep.sock
== backup
recovery record for 12D3KooWLcn422yoEPGubPEFStGFjTRnSvFHinqGTUoUastewoi8 written to $R/rec
```

## What it shows

- `endpoint init` runs with no `config.yaml` and no daemon. It prints
  the id, then the `key:` and `alias:` lines, and writes the key
  owner-only under the state directory's `endpoint-keys/`.
- The control: the entry by `id` stops the daemon at load with
  `EndpointIdNotDerived`, and the refusal names the command and the
  entry to write.
- The entry the guide now gives loads. The daemon serves, and
  `endpoints list` shows the row enabled and the default.
- With the endpoint key at 0644, the daemon still starts. It logs
  nothing about the key at `info`, and `endpoints list` shows the same
  row. The reader refuses a file that is not owner-only
  (`read_private_within`, `PrivateReadError::NotPrivate`). The loader
  maps a refused read to the key-missing state
  (`crates/config/profile-config/src/load.rs`,
  `KeyMissing::Unreadable`). So this endpoint loaded key-missing and did
  not stop the daemon. This run observed the start and the listing; it
  did not read the key state from the daemon, since `endpoints list`
  does not print it.
- `identity backup` succeeds on the profile, which now has an endpoint
  key beside the node key.
