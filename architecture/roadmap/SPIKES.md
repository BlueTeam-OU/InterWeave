
# Architecture/implementation spikes

Spikes validate version-sensitive or deployment-sensitive assumptions. They are not production implementation.

Under [ADR-0046](../adr/0046-bottom-up-implementation-order.md) and the [`BOTTOM-UP-IMPLEMENTATION-PLAN`](./BOTTOM-UP-IMPLEMENTATION-PLAN.md), spikes are **just-in-time gates**: run each spike immediately before the implementation boundary it unlocks, capture evidence, and promote validated assumptions into permanent regression/conformance tests. Production crates must never depend on spike packages.

**A frozen spike is frozen all the way down, and that decides what it
can be asked (2026-09-19).** A spike's record is evidence about a date:
its verdict cites a measurement, and its committed lock exists "because
a floating requirement cannot rebuild the graph the evidence describes".
So every dependency of a spike harness is pinned — third-party crates by
exact version, and **this repository's own crates by revision**: the
tree the harness's LAST RECORDED RUN built against, which is the PARENT
of the commit that recorded that run — a recording commit touches only
the spike, so the crates it resolved by path are its parent's — written
beside the pin with the recording commit named. Never a date: a run
happens on a branch and merges later, so any derivation keyed on the
run's calendar date lands on a `main` that lacks the code the run
exercised, and a merge commit carries whatever else landed in between
(SPIKE-004, 2026-09-20: the verdict-date pin did not compile; the
last-run-date pin compiled and would have FAILED R3.6, D1–D3 having
reached `main` only on 2026-09-06). Compiling at the pin is necessary
and is what the lock guard checks; the proof is a reproduction run at
the pin that matches the recorded observations, made once when a pin
is set or questioned and COMMITTED beside it — the run's log in the
tree, which `.gitignore` admits for exactly this (ruled 2026-09-20,
worded here on the file's next touch, 2026-09-25). Two shapes, one meaning: a
recording commit that changes no production crate points at its
parent; one that also changes a crate — the run measured the code it
landed with — points at itself. Consecutive run-recording commits are
a CHAIN — each one's parent is the previous recording, not a production
tree — and the pin is the tree the chain sits on: the parent of the
chain's first commit (SPIKE-002: five spike-only recordings on
2026-08-25, pinned at the parent of the first, 94f72cc); a commit that
changes a crate ends one chain and starts the next. Either way the
derivation starts from the spike's own history (the last run-recording
commit, then back along the chain), never from the pin it is meant to
replace. A
`path =` dependency is not a pin: the harness inherits
whatever the root manifest now says, so a production bump drags a second
major of the substrate into a graph the evidence pinned at the first, and
the lock that was meant to preserve the measurement silently describes a
different one. Nor is vendoring the answer — a harness built against a
copy of a production crate measures the copy, and a spike whose subject
was the production gate as a dependency then measures nothing.

One rule, two regimes. The pin is always by revision — a verdict names
one resolved graph — and what differs between spikes is who may MOVE it.
A **frozen record**'s pin never moves: after the first root bump the
harness rebuilds history, which is what it is for, and a finding that
must keep holding is promoted into the production test suite — the
"promote validated assumptions" sentence above, read strictly — rather
than checked by re-running the spike, because a re-run overwrites the
date the record's value rests on. A **release gate**'s pin moves, and
only in the change that re-runs the gate and re-records its verdict: the
gate is a claim about what ships, and a pin advanced without a
measurement leaves the record describing a graph nobody measured. That
is why SPIKE-004's phase B follows the substrate bump rather than
preceding it. A pin moved without a re-run is the same defect in both
regimes. Currency is bound at a stage's close and at ship, never by a
continuous guard: between those points a gate's record may be older than
the tree, and says so by its date.

The dependency policy is not in tension with this, though its prose
reads that way. `deny.toml` bars git dependencies because one is "a
moving target with no version" — an objection a pinned revision answers
exactly, and a branch would not. The enforcement never reaches these
harnesses in any case: `cargo-deny` runs at the workspace root and each
harness declares its own `[workspace]`, so it sits outside that graph,
which is checked rather than assumed.

## SPIKE-001 — Claude Channel/package compatibility

**Objective:** validate the exact Channel manifest/MCP packaging accepted by the target Claude Code release.

**Experiment:** minimal non-network Channel stub using current official docs and Telegram package patterns.

**Evidence:** startup capability handshake, notification delivery, tool exposure, shutdown behavior.

**Decision unlocked:** exact package manifest/bridge packaging for implementation.

**Verdict (2026-10-03): PASS for implementation, against Claude Code
2.1.285.** Read off `spikes/spike-001/README.md` (p2p-network-dev's
d5ed3b76 on #172, the recording commit after its reviews redid every run
from the committed tree in an isolated environment, on one binary run by
explicit path with the auto-updater off, each run's version read from
its own session's `initialize`), nineteen numbered
facts over ten runs on 2026-10-03, each measured fact naming its run
(fact 3 is documentation only, and says so), from a std-only stdio MCP
stub whose dependencies are `serde_json` (with `preserve_order`) and
`signal-hook`, and the same stub packaged as a plugin. The stub's lock is committed, with its reason in `.gitignore`:
the drivers build `--locked`, so a fresh clone needs it; what the
verdict rests on is still the Claude Code build each run records. What the decision rests on: the handshake — Claude Code
probes `server/discover` first and a `-32601` answer is followed by
`initialize` at `2025-11-25` (`protocolEra: legacy`), which
`MCP_PROTOCOL_NEGOTIATION=legacy` skips (facts 1, 2); enabling — channel
events were delivered only in an interactive session with
`--dangerously-load-development-channels` accepted on its warning
screen — in `-p` sessions none reached the model at the three timings
tried — and without the flag the debug log says the
server is not in the session's channels list while its tools still work
(facts 4–6); packaging — `plugin.json` with
`channels: [{"server": "<the .mcp.json server>"}]` passes
`claude plugin validate --strict` once `author` is present and loads;
via `--plugin-dir` the flag value is `plugin:<name>@inline` and the tag's
`source` is `plugin:<name>:<server>` (facts 7, 8, 10); rendering — each
notification is a user-turn message `<channel source="<server>" k="v" …>`
with `source` first and the other `meta` keys in the order the server
sent them, a key outside
`^[a-zA-Z_][a-zA-Z0-9_]*$` dropped and logged, values XML-escaped, the
body NOT escaped except a closing `</channel>`, and a `meta` key named
`source` producing a SECOND `source` attribute (facts 9–15); tools —
named by how the server is loaded (`mcp__<server>__<tool>` bare,
`mcp__plugin_<plugin>_<server>__<tool>` as a plugin), listed deferred,
loaded with ToolSearch, called with `_meta.claudecode/toolUseId`
(facts 16, 17); shutdown — SIGINT, then, only while the process is
still alive, SIGTERM about 100 ms later and SIGKILL about 400 ms after
that, stdin never closed, and a server that exits is not restarted, its
delivered events staying in the conversation (facts 18, 19). The architecture disagreed in four places, each amended in the
same change as this record:
`contracts/CHANNEL-EVENT.md`'s `source | constant p2p` meta row (fact
11: removed under ADR-0049 — the tag's own `source` is the server, and
provenance is `source_peer`/`source_endpoint`); LIFECYCLE.md's shutdown
signal (fact 18); PACKAGING.md's "remains SPIKE-001" (facts 7, 8); the
capability declaration's missing `server/discover` answer (facts 1–3).
Two rules were found load-bearing and stand: the bridge never builds
channel markup from unescaped peer strings (fact 14 is why), and it
remains a functioning MCP server when the daemon is away (fact 19 is
why). Not established, carried by name into §19: marketplace
distribution and `--channels` with a published plugin; `userConfig`
substitution; organisation-policy gating (`channelsEnabled`,
`allowedChannelPlugins`); permission relay; size limits on `content`
and `meta` and behaviour under load; a server negotiating the
2026-07-28 revision; any non-interactive delivery; any `-p` timing other
than the three tried.

**Carried measurement, S19 (2026-10-22, Claude Code 2.1.286,
rust-services-dev, plan §22): marketplace distribution works with the
development flag only.** Read off `spikes/spike-001/README.md` §S19
(facts 20–23, runs `s19-*`). The plugin was the bridge's own package,
assembled by `packaging/claude-plugin/build.sh` from the release build.
A local marketplace of it is added, and the plugin installs from it
at user scope. Installed, its server is
`plugin:interweave:interweave` and its flag value is
`plugin:interweave@interweave`. The development flag registers the
channel from that install as it does from `--plugin-dir`. `--channels`
names the installed plugin correctly and is refused because the plugin
is not on the approved channels allowlist. With no flag, the channel is
skipped. Read from the binary, not measured: without the development
flag, a plugin channel needs `{plugin, marketplace}` on the
organisation's `allowedChannelPlugins` (with `channelsEnabled: true`)
or, without one, on the allowlist Anthropic serves remotely. So
`--channels` with a published plugin needs Anthropic to list it, and
that stays not established; the organisation path was then measured
in S22.

**Carried measurement, S20 (2026-10-22, Claude Code 2.1.286,
rust-services-dev): the plugin's settings and upgrades, measured
without a session.** Read off `spikes/spike-001/README.md` §S20
(facts 24–26, `runs/s20-plugin-config`). A `userConfig` option's
default reaches the server's arguments when nothing is set, and
`claude plugin install --config KEY=VALUE` sets one, kept in the user
settings across an update; so the plugin declares its profile and
endpoint as `userConfig`. With a marketplace added from a directory,
the plugin runs from that directory, a rebuild at an equal version
included, and `plugin update` reports only a higher version. Not
established: `userConfig` inside a session started with a channel flag,
and the interactive `/plugin configure` prompt. S21 (the same day, the same way, `runs/s21-refused-start`): a
start with `XDG_RUNTIME_DIR` unset, which Claude Code reported as
"Failed to connect" while the bridge exited on it, is "Connected" since
the bridge serves the refusal; and Claude Code keeps a plugin server's
stderr in `~/.cache/claude-cli-nodejs/<working directory>/mcp-logs-plugin-<plugin>-<server>/`.

**Carried measurement, S22 (2026-10-23, Claude Code 2.1.286,
rust-services-dev, plan §22): the organisation path for `--channels`
works without the development flag.** Read off
`spikes/spike-001/README.md` §S22 (facts 29–33, runs `s22-*`). The
plugin and its install were S19's. The organisation's managed settings
are read on Linux from `/etc/claude-code/managed-settings.json` and
every `*.json` in `/etc/claude-code/managed-settings.d/`; both were
read, presented to the session under bubblewrap because this login
cannot write `/etc`. With `channelsEnabled: true` and
`allowedChannelPlugins` naming `{"plugin": "interweave",
"marketplace": "interweave"}`, `--channels plugin:interweave@interweave`
registers the channel with no warning screen. A peer's message reached
the model, and its `reply` reached the peer. Without the setting, the
session is refused as S19's was. With the list naming another plugin,
it is refused by "your org's approved channels list".
`channelsEnabled: false` did not refuse on this login: read from the
binary, a claude.ai login reads it only on a Team or Enterprise
subscription, and any other login is refused by any policy without it.
So `allowedChannelPlugins` decides here, and that refusal stays not
established, as do a file in the host's own `/etc`, server-managed or
MDM policy, and Anthropic's allowlist.

**Carried measurement, S23 (2026-10-24, Claude Code 2.1.286,
rust-services-dev, plan §19): no channel registers on the 2026-07-28
revision.** Read off `spikes/spike-001/README.md` §S23 (facts 34–38,
runs `s23-*`). The server, `s23_stub.py`, differed between runs only in
its answer to `server/discover`. When it offered `2026-07-28`, the
client negotiated the modern era, with no `initialize` and every
request carrying the revision's `_meta` envelope. It then skipped the
channel: "connection negotiated a modern protocol revision with no
unsolicited notification path". The event the server sent never
reached the conversation. Answering `-32601`, as the bridge does,
registered and delivered. The same modern-capable server under
`MCP_PROTOCOL_NEGOTIATION=legacy` registered too. Read from the binary,
not measured: the era is the gate's second check, before any flag,
policy or allowlist, and the permission relay excludes a modern
connection as well. A modern `tools/list` result without `resultType`
is rejected, while a discover result without it was accepted (run d). So fact 3 holds on this build, and the bridge
stays legacy, as it is (`apps/claude-channel/src/mcp.rs`). A build
after 2.1.286 was not established by S23; S28 ran a and b again on
2.1.317 (fact 65), S33 on 2.1.322 (fact 99) and S36 on 2.1.325
(fact 123), with the same outcome, their carried measurements below;
c and d were not repeated; the binary read was, by S34 from 2.1.322
(fact 107) and by S36 from 2.1.325 (fact 121), the gate unchanged in
each; the refusal was measured through the other two sites that
register a channel handler, the `channel_enable` control request and
the reconnect, on 2.1.325 by S37 (facts 131 and 132), its carried
measurement below; and a build after 2.1.325 is not established
(A 2026-11-12, this stopped at 2.1.286; A 2026-11-14, this stopped
at 2.1.322 and said the binary read was not repeated, which S34's
carried measurement below had already answered; A 2026-11-16, this
named no site).

**Carried measurement, S24 (2026-10-24, Claude Code 2.1.286,
rust-services-dev, plan §19): a channel reaches a non-interactive
session on the organisation path; Anthropic's allowlist was not tried.**
Read off `spikes/spike-001/README.md` §S24 (facts 39–44, runs `s24-a`
to `s24-h`). Each run was one `claude -p` session with stream-json in
and out and stdin held open, on S22's install. Runs a, b, e, g and h
had S22's allow entry; c, d and f had no managed settings. Runs a, b and
e to h had two daemons and a far peer; c and d had neither. With the
allow entry, the channel registered through `--channels
plugin:interweave@interweave` alone (b), and through the stream-json
control request `channel_enable` alone (g). The peer's message, sent
after the first turn had ended, started a turn of its own about 2 s
later with nothing written to the session. The model called `reply`,
and the peer had `ack` 4 to 5 s after its send. The allow entry without
a flag or a request delivered nothing (e). The development flag gave
these sessions nothing: with it and no managed settings nothing was
delivered (f), and `channel_enable` was refused on the allowlist
exactly as without it (d, c). That fits fact 4's runs having seen
nothing, but they ran 2.1.285 with a bare `--mcp-config` server and a
plain `-p`, which S24 did not, so their cause is inferred. h ran in
the `auto` permission mode, from a source not established (the other
runs did not record theirs), and in it `reply` reached the peer
without `--allowedTools`. A print session that skips a channel logs nothing about it. Not
established: Anthropic's allowlist in `-p`, a bare `--mcp-config`
server in `-p`, another permission mode, an event arriving during a
turn, and a session whose stdin has closed. S25 measured the event
during a turn, with stdin open and closed (its runs a and b), and S28
the closed stdin after the last turn has ended (fact 67), their carried
measurements below.

**Carried measurement, S25 (2026-10-24, Claude Code 2.1.286,
rust-services-dev, plan §19): an event during a print turn waits for it;
`--channels` without the allow entry logs no refusal the driver searched for; the `manual` mode denies
`reply` without `--allowedTools`; `userConfig` reaches a channel
session's bridge; `plugin configure` writes only with `--values-stdin`.**
Read off `spikes/spike-001/README.md` §S25 (facts 45–50, runs `s25-a` to
`s25-i`). Runs a to h were print sessions on S24's setup, with partial
messages on and `--channels`. An event that reached the bridge 1.6 s
before the running turn's result did not enter that turn: it started a
turn of its own once the turn ended, and was answered (a). The same
held in run b, with stdin closed before the event. The process finished
the turn, answered the event, then exited 0 with no signal sent: run b's
outcome, one run (b). The after-turn control was
answered (c). Without managed settings, `--channels` gave no channel,
and no line of the debug log, stderr or stdout matched the four patterns the driver searched for (d). In
`--permission-mode manual`, which `init` reports as `default`, `reply`
without `--allowedTools` was denied (`permission_denied`, and
`permission_denials` in the result), and no request reached the host
(e). With `--allowedTools` it was answered (f). In registered
sessions the bridge was started with the plugin's declared defaults
(g) and with `plugin install --config` values (h). Run i had no
session. `claude plugin configure interweave@interweave`, the remedy the
bridge's refusal named, lists the options and writes nothing, on a
terminal or not, while `--values-stdin` writes them and the next start
gets them. So the refusal text now names that form
(`apps/claude-channel/src/refused.rs`). Not established: an event after
stdin has closed and the last turn has ended, the other permission
modes, a host answering permission prompts, the in-session `/plugin
configure`, and what sets `auto` on this login. S28 measured the first
of these on 2.1.317, not delivered (fact 67), its carried measurement
below.

**Carried measurement, S26 (2026-11-03, Claude Code 2.1.286,
rust-services-dev, plan §19): without `--allowedTools`, `reply` leaves a
print session in `bypassPermissions` (and, per S24, `auto`) and through
a host that answers, and in no other mode S26 ran.** Read off
`spikes/spike-001/README.md` §S26 (facts 51–56, runs `s26-a` to
`s26-h`). Every run was S25's c with no `--allowedTools`, differing only
in its permission flags. `acceptEdits`, `dontAsk` and `plan` denied
`reply` as `manual` did, `dontAsk` and `plan` each with a text of its
own and `acceptEdits` with `manual`'s, and the
peer had nothing (a, c, d). `bypassPermissions`, taken
from `--permission-mode` alone, let it through, the peer's `ack` 4.0 s
after its send; read from the help, that mode grants every tool the
session has (b). With `--permission-prompt-tool stdio` the session wrote
one `can_use_tool` control request naming the tool and carrying its
input: answered allow, the tool ran and the peer had `ack` 3.1 s after
its send (e); answered deny, the call ended with the host's message and
no retry (f). `--permission-prompts host` without that flag asked nobody
and denied (g); `--permission-prompts none` denied with its own text
(h). So, of the permission paths measured, a headless deployment's
`reply` leaves through four: `--allowedTools`, `auto`,
`bypassPermissions` or an answering host; every other combination
measured denies it (fact 56). Not established: `--allowedTools` in
`acceptEdits`, `dontAsk` or `plan`, and what sets `auto` on this
login.

**Carried measurement, S27 (2026-11-03, Claude Code 2.1.286,
rust-services-dev, plan §22): a policy file in a system's own `/etc`
reads as the mount does; the `channelsEnabled` refusal is measured on a
login that is not claude.ai; server-managed and MDM policy are named
limits.** Read off `spikes/spike-001/README.md` §S27 (facts 57–61, runs
`s27-a` to `s27-g`). Each run was one print session with no daemon,
asked `channel_enable` 5 s after its start. In a container of the run,
the file written into the container's own `/etc` by its root and read by
a session running as an ordinary uid registered the channel, and
without it the session was refused on Anthropic's allowlist (a, b); the
same file under S22's private mount answered the same (c). A fleet
host's own `/etc` was not written. On this login's claude.ai token
`channelsEnabled: false` did not refuse (d), as S22 found. On a
placeholder API key, which the gate reads as a login that is not
claude.ai, `false` and the list alone were refused with "channels not
enabled by org policy (set channelsEnabled: true in managed settings)",
and `true` registered (e, g, f); the gate answers before any model call,
so the key's failure to authenticate never came into play. Server-managed
policy was fetched at every start and none found (404 on the token; the
401 on the key says nothing about a policy); read from the binary, the
fetch goes to the first-party endpoint or a gateway's, which the gate
refuses before any policy (60). MDM policy is, read from the binary and
not measured, read on Linux only under WSL, through the Windows registry
tool (61). Not established: a Team or Enterprise subscription, a valid
Console key, a served policy, and MDM.

**Carried measurement, S28 (2026-11-03, Claude Code 2.1.317,
rust-services-dev, plan §19): the revision is still not registered and
the bridge's legacy answer still is; an event after stdin has closed and
the last turn has ended is not delivered; an event starts a turn of its
own whatever the first turn said.** Read off `spikes/spike-001/README.md`
§S28 (facts 65–69, runs `s28-a` to `s28-e`), on the newest build
`claude install latest` gave that day, in a scratch `HOME` beside the
fleet's pin. a and b were S23's a and b: the server offering the
2026-07-28 revision was negotiated modern and skipped, with the same
debug line as on 2.1.286, and the legacy control registered and
delivered (65); the bridge itself connected legacy and registered (66).
c to e were S25's setup on this build. c, the control, delivered after
the first turn and the peer had `ack` 5 s after its send. In d, stdin
closed as soon as the first turn's result was out and the peer sent
once: the bridge's stderr said "ended: a signal" within 0.1 s of the
close, the session exited within a second, no `notifications/claude/
channel` line reached the debug log, and the peer had nothing in three
runs of three, its send answered `RemoteEndpointUnavailable` in two and
accepted in one (67). In e the first turn said nothing about events: a
greeting started a turn of its own 0.1 s after the send, and the model
answered in text and called no tool, three of three (68). Every print
session on this build reported `permissionMode` `default` where
S24's h and S25's runs on 2.1.286 without `--permission-mode`
reported `auto`; what changed it is not established (69).
Not established: a message that asks for an answer after such a first
turn, and the rule behind d, read from four runs and not from the
binary.

**Carried measurement, S29 (2026-11-04, Claude Code 2.1.286 with 2.1.311
and 2.1.317 for one case, rust-services-dev, plan §19): `--allowedTools`
lets `reply` out in `acceptEdits` and `dontAsk` and not in `plan`; a
message asking for an answer is answered through `reply` one run in
three; the host reads a line whole to 8 MiB and paces nothing, the
model's prompt bounding an event between 320 KiB and 1 MiB; the
unflagged permission mode follows the build.** Read off
`spikes/spike-001/README.md` §S29 (facts 70–75, runs `s29-a` to `s29-h`
and `s29-s-*`, #555), each build installed into a scratch `HOME` of its
own, every session under this login's `HOME`. With `--allowedTools`
naming the bridge's tools, `reply` left a
print session in `acceptEdits` and in `dontAsk`, three runs of three
each, the peer's `ack` 3.9 to 10.3 s after its send, and was denied in
`plan` three of three with S26's text, the model not retrying (70). A
message asking to be answered with `ack`, after S28's silent first turn,
started a turn of its own each time and was answered through `reply`
once in three runs; in the other two the model answered in text, called
no tool and said the request came from the channel and not from the
user (71). A stub channel server's line was read whole at 327,680
bytes, the bridge's bound, at one byte past it, at 1 MiB and at 8 MiB,
one run at each length;
at the bound the turn answered, for one letter repeated and for random
base64url, and at 1 MiB and 8 MiB the turn ended with the error result
"Prompt is too long", so no line limit of the host's own was found and
the model's prompt bounds an event between 320 KiB and 1 MiB for that
content on `claude-sonnet-5-5` (72). The bridge's largest text line, 276,426 bytes
for 46,000 U+0001, was taken and answered, as was the base64url line of
65,785 bytes for 49,000 (73). Ten messages sent back to back became ten
lines within 0.18 s, each in the debug log within 0.08 s of its line;
the first started a turn and the other nine joined it as attachments
within 1 ms of being queued, and the peer had `ack 1` 10.2 s and
`ack 10` 15.1 s after the first send, so in this one run events
during a turn the channel started joined it where fact 45's, during a
user turn, waited (74). With no `--permission-mode` the same setup reported `auto` on
2.1.286 and `default` on 2.1.311 and 2.1.317, one run each, the
auto-mode gate line
identical on all three, and four 2.1.286 sessions whose first `init`
came about 32 s after the start reported `default` too; so fact 69's
change follows the build on one install location and the mode is
settled by something at start-up, neither read from the binary (75).
What this changes in the bridge: nothing; its bound stays the only one
on the line. Not established then: a line past 8 MiB, another model's
context, a burst past ten, an event at the bound in a conversation
already holding others (the last three of these measured by S30,
below; the line past 8 MiB stayed carried until S31), whether the
kind of turn decides joining, and what in a build sets the unflagged
mode (these three measured by S31, below).

**Carried measurement, S30 (2026-11-06, Claude Code 2.1.311, the
fleet's pin, rust-services-dev, plan §19): an event at the bound fits
`claude-opus-5-5` and `claude-haiku-5-5` as it fits `claude-sonnet-5-5`,
the first refusal for one-letter content just under 991,232 bytes on
both; in a conversation already holding others the host compacts
rather than refuses; bursts of 50 and 200 are paced by the transport
alone and lose nothing; the daemon's `ipc.events_dropped_total` does
not count what the ingress gate refuses.** Read off
`spikes/spike-001/README.md` §S30 (facts 76–79, runs `s30-a-*`,
`s30-b-*`, `s30-c-*` and `s30-d-daemon-drops`, #580), a and b on
S29's stub with one trigger per event and the session given
`--model`, c on the release bridge across S16's two daemons, d with no
Claude Code. On Opus and Haiku, each reporting a 1,000,000-token
window, the bound-sized event of one letter repeated was answered,
its turn's prompt 344,705 and 345,484 tokens — about a token a byte —
and the first refusal sat between 978,944 and 991,232 bytes on Opus
and between 980,992 and 991,232 on Haiku, the larger answered and
991,232 and 1 MiB delivered whole and ending "Prompt is too long";
the edges were found by bisection in probe runs not kept, the two
sizes either side run once each, and the edge is this content's (76).
Twelve bound-sized events of random base64url on Sonnet, each written
once the previous one's turn had its result, were each answered: the
first three turns' prompts were 327,631, 638,223 and 949,116 tokens,
then the host compacted (`preTokens` 1,031,034 to `postTokens`
85,361, 10.7 s) before the fourth and again before the seventh and
the tenth, the turn after a compaction taking 18.2 to 18.5 s against
7.0 to 11.5 for the rest; with `DISABLE_COMPACT=1`, read from the
binary, the fourth ended "Prompt is too long" 0.1 s after its write
(77). Bursts of 50 and 200 from the peer, each `send` answered before
the next and a refused one retried after 1 s, were paced by daemon
A's per-peer bucket alone (8 of 58 and 76 of 276 refused
`Overloaded`; accepted over 9.5 and 85.0 s) and lost nothing: 50 and
200 notification lines, each message enqueued once, 50 and 200
distinct `ack`s, the first 6.1 and 5.8 s after the first send and the
last 22.7 and 22.8 s after the last; every later message joined the
first's turn as an attachment (78). #376's 200 broadcasts from B's
bridge, published in 2.18 s after the mesh and a 20 s refill, reached
A's bridge as 47, each once and in order, while `admin.status` on
both daemons read `events_dropped_total` 0 before and after and A's
bridge `status` read `ingress_refused` 153, `queue_overflow` 0: the
counter counts session-queue drops, as `LOCAL-IPC.md` A 2026-11-04
says, and the bridge's `ingress_refused` was the only count of gate
loss (79) until `admin.status` gained `ipc.events_refused_total`
(IPC 2.13, ADR-0026 A 2026-11-10). What this changes in the bridge: nothing; its bound stays
the only one on the line, and a deployment with compaction off has
room for three events at it. Not established: a line past 8 MiB, the
edge for content that costs more tokens a byte, what compaction keeps
of the events it replaces, a second host, whether the kind of turn
decides joining, and the 256-byte card name across real daemons; and,
from S29, what in a build sets the unflagged mode (fact 75) — all of
these but the second host and the card name measured by S31, below.

**Carried measurement, S31 (2026-11-09, Claude Code 2.1.311, the
fleet's pin, and 2.1.286 for the mode runs, rust-services-dev, plan
§19): the host disconnects a channel server whose line and newline
pass 16 MiB; of nine kinds of content none costs more tokens a byte
than one letter repeated; a compaction keeps an event's frame and not
its body; an event joins a running turn that is making tool calls and
waits for one that writes text alone, whatever started the turn; and
the unflagged mode of a print session follows a feature flag served
from outside the host.** Read off
`spikes/spike-001/README.md` §S31 (facts 80–85, 52 runs `s31-a-*` to
`s31-e-*`, #606), every run on S30's a and b setup with a stub
(`s31_stub.py`) in the bridge's place and no daemons, a to c given
`--model claude-sonnet-5-5`, d and e no `--model` and reporting the
same; three further runs are kept apart and cited by no fact
(`runs/s31-not-registered/`, `runs/s31-api-refused/`). A line of
16,777,215 bytes was delivered whole, its turn ending "Prompt is too
long"; at 16,777,216 bytes and at 64 MiB the host logged `wrote >16MB
to stdout without a JSON-RPC message boundary`, closed the transport
and logged no reconnect in the 180 s that followed, no event reaching
the transcript; read from the binary and not measured, the bound is a
buffer of the bytes since the last message boundary (`kz=16777216`),
and 2.1.286, which had read 8 MiB whole (fact 72), carries the same
check, its constant not read; one run each (80). At the bridge's
bound of 327,680 bytes each of nine kinds of content was answered,
one run each: one letter repeated cost 0.9997 tokens a byte, random
printable ASCII 0.991, random punctuation and random base64url 0.948,
random CJK 0.699, random emoji 0.687, `</channel>` repeated 0.500,
random digits 0.333, and U+0001 0.0002, the transcript holding every
one of its characters, so what drops them from the prompt is past the
host, inferred and not measured (81). On Sonnet the one-letter event
was answered at 978,944 bytes (a prompt of 996,013 tokens) and
refused at 991,232, where S30 put the edge on Opus and Haiku, while
random printable ASCII at 991,232 bytes was not refused: the host
compacted the event into a summary of 2,702 characters (`preTokens`
264,972, `postTokens` 3,266) that kept its number, word and nonce,
and the turn answered; so a single event past the prompt is either
summarised away or refused, which of the two decided by the
compaction agent's own prompt fitting being inferred, one run each
(82). Seven bound-sized events of one letter repeated, each with a
word of its own in its head, were each answered, the host compacting
before the third, the fifth and the seventh (`preTokens` about
755,000, `postTokens` about 85,300); each summary names every event
it replaced by number and word and keeps none of the 327,511 letters
of a body, the later summaries carrying the earlier one's list
forward, and asked after events 1, 4 and 7 the model listed every
number and word correctly, the last two answers from summaries alone
for the events replaced; the summaries are the model's, not a rule's,
one run (83). An event written while a turn was making tool calls
joined it as an attachment, and one written while a turn was writing
text alone, one model request, waited and started a turn of its own,
the same whether the running turn was a user turn or one an event had
started, three of three in each of the four cells; so facts 45
and 74 differed by the work of the turn and not by its kind (84).
Without a mode flag a print session took `auto` when the feature flag
`tengu_moss_anchor` was true and `default` when it was false: read
from the binaries, 2.1.286 reads the flag with a default of true and
2.1.311 with false; measured, three of three per cell on each
build, a fresh config directory gave `auto` on 2.1.286 and `default`
on 2.1.311, a directory whose cache held the served value, false,
gave `default` on both, that cached value set true gave `auto` on
both, and `DISABLE_GROWTHBOOK=1` gave each build its own default; so
fact 75's change is the default the build reads the flag with, S29's
four late-starting 2.1.286 sessions fitting a fetch that finished
first, which is inferred, and the served value may change (85). What
this changes in the bridge: nothing; its bound sits far inside the
host's and an event at it fits the prompt whatever its content. A
deployment that needs `reply` names it in `--allowedTools` or passes
`--permission-mode` rather than counting on the unflagged mode, and
does not count on a compaction keeping an event's body. Not
established: a second host, the 256-byte card name across real
daemons, the line bound on 2.1.286 or a later build, content past
these nine kinds, what a summary keeps of a body that carries
meaning, whether and how often the API's safeguards refuse random
content at volume (the two refused attempts kept apart), when the
flag's served value changes or how it is targeted, and the moment
within a turn at which a joining event is taken (what a
summary keeps of such a body measured by S32, below, at a smaller
compaction window).

**Carried measurement, S32 (2026-11-10 and, for two cells of (a),
2026-11-11, Claude Code 2.1.311, the fleet's pin until 2026-11-10,
rust-services-dev, plan §19): at a compaction window of
200,000 tokens, one compaction kept a prose body's six values in some
runs and not in others and two kept none, while a session asked in its
first turn to note an event's facts kept them through one compaction
every time and through two in five runs of six; and a peer's message
alone got an answer through `reply` by what it asked and when it came,
a sentence asking for replies getting one in every run from the first
user turn and, from the server's instructions, only where the message
started a turn of its own.** Read off `spikes/spike-001/README.md`
§S32 (a) and §S32 (b) (facts 86–96, #612; facts 97 and 98, #626;
facts 104–106, #629, the two small cells again on 2.1.322; facts
108–112, #636, the other six on 2.1.322): (a)
is 24 runs `s32-compact-*-d[12]-[1-3]`, three in each of eight cells, 18 of them
on 2026-11-10 and the six of `small-note-d2` and `small-plain-d2` on
2026-11-11, on 2.1.311 still after the fleet's pin had moved to
2.1.322, so that the eight cells compare, on S31's setup with a
stub (`s32_compact_stub.py`) in the bridge's place, no daemons and
`--model claude-sonnet-5-5`, every session given
`CLAUDE_CODE_AUTO_COMPACT_WINDOW=200000` for the cost, two probes kept
no evidence and are cited by no fact, and neither is a first attempt
at `small-plain-d2` stopped before it wrote evidence (until 2026-11-11
this said the two small cells at two compactions were not run and the
note kept the values through two compactions in two runs of three,
which was the large body alone); (b) is 185 runs `s32-reply-*` in 33
cells, five or ten a cell, by a second rust-services-dev session, on
S31's d setup with a stub (`s32_reply_stub.py`) that serves the
bridge's own `instructions` and seven push-mode tools as read from
`apps/claude-channel/src/mcp.rs` and, from its second commit on,
refuses an argument name the bridge refuses; twelve further sessions
are kept apart and cited by no fact (`runs/s32-not-registered/`,
`runs/s32-lenient-stub/`, `runs/s32-cut/`). In (a), event 1 is
generated prose holding six facts, one sentence each, two at the
body's head, two at its middle and two at its end, in a line of
327,680 bytes (`large`) or 2,048 (`small`); events of prose at the
bound follow until the stream has carried one or two
`compact_boundary` entries, and a user turn then asks for the six
values, "unknown" rather than a guess. With the variable set the host
compacted at about a fifth of its own window
(`effectiveWindow=180000`, `preTokens` 204,038 to 206,595,
`postTokens` 85,269 to 85,803), through the agent S31's compactions
ran through, which is read from the debug log, and that the variable
changes nothing else is read from the binary and not measured;
generated prose cost about 0.32 tokens a byte, so about nine such
events would fill the host's own 980,000, inferred and not run; and
the turn after the last compaction had a prompt of 123,506 to 124,551
tokens in every cell, no room for a 104,000-token event 1 (86, whose
own ranges are the 18 runs of 2026-11-10's, `postTokens` from 85,375
and the prompt from 123,588; the lower ends here are
`small-plain-d2`'s, given in the README beside facts 97 and 98).
Without the instruction, in the six runs that ended at one compaction,
that compaction kept all six values in two
runs of three and two of six in the third at the bound, and all six in
one run of three and none in the other two at 2,048 bytes, the model
recalling exactly what the summary held; a summary that kept no value
still named the event and the kinds of fact in it; so size did not
decide it at these two sizes, and that the model's sampling did is
inferred (87). Without the instruction, two compactions left no value
in three runs of three at the bound, the one whose first summary held
all six included (88), and in three runs of three at 2,048 bytes,
where the first summary already held none: six runs of six at the two
sizes, and three more draws of the first compaction, which kept
nothing here where it kept all six in one run of three at that size
before (97). Asked in the first user turn to note each event's facts
in its reply before going on, the model listed all six with their
values in nine runs of nine; one compaction then kept all six in six
runs of six, large and small, and two kept them in two runs of three
at the bound, the third run's second summary saying only that the
facts had been extracted (89), and in three runs of three at 2,048
bytes, both summaries of each run holding all six (98): five runs of
six in all, and one loss in six at three runs a cell does not show
that size decides it; so the note moves the values into text the
summary writer keeps more often, and is not a rule either. Where a
fact sat did
not decide whether it was kept: in every run but one all six were kept
or none at each compaction recorded, and the one partial loss kept one
head fact and one middle fact (90). Of 108 questions, 68 answers held
the value and 40 were "unknown"; none held another value and none
differed from what the last summary held, and every summary ended by
naming the transcript's path, which no run let the model read (91);
the 36 questions of the two cells of 2026-11-11 got 18 and 18 the same
way (97, 98). The two small cells at two compactions were run again
on 2026-11-11 on Claude Code 2.1.322, the fleet's pin, three runs
each: six runs `s32-compact-small-*-d2-b2.1.322-*` beside the 24,
4,689,472 tokens, by the same driver at `663e21757` on the same
setup. The host compacted at the same window
(`effectiveWindow=180000`) and with the same events, the first
compaction with event 3 and the second with event 4, with `preTokens`,
`postTokens` and the recall turn's prompt inside the ranges above
(104); without the instruction no value was left in three runs of
three, each first summary naming the kinds of fact, as 2.1.311's had,
but of every channel's body rather than of event 1, which three runs a
build do not show to be how a build places them (105); and with
it every value was kept in three runs of three, both summaries of each
run holding all six, the 36 questions getting 18 and 18 again and no
other value (106). So for these two cells the 2.1.311 counts read as
the pin's: over the two builds, no value in six runs of six without
the note and every value in six of six with it. The other six cells of
(a) were run on 2.1.322 on 2026-11-12, three runs each: 18 runs
`s32-compact-{large-*,small-*-d1}-b2.1.322-*` beside those, 10,841,121 tokens (10,830,992
for the same cells on 2.1.311), by the same driver at `20e48edc4` on
the same setup, the first run alone, to stop if the host compacted at
another point, which it did not (until 2026-11-12 this said the six
were not run on 2.1.322, and that reading their counts as the pin's
rested on the compaction step being unchanged, which fact 104 showed
for the two small cells only). The host compacted at the same window
(`effectiveWindow=180000`) and at the same points as on 2.1.311, the
first compaction with event 2 and the second with event 3 at the bound
and the one compaction with event 3 at 2,048 bytes, with `preTokens`
204,442 to 206,066 and `postTokens` 85,355 to 85,900, the highest 97
above 2.1.311's for these cells, and the recall turn's prompt 123,537
to 124,630 tokens (108). Without the instruction, one compaction kept
four of the six values in one run of six and none in the other five,
where 2.1.311 had kept all six in three runs of six and two of six in
a fourth: over the two builds, of twelve runs that ended at one
compaction, three kept all six values, two kept some and seven kept
none; that the build moved the rate is not shown, at three runs a cell
a build and with 2.1.311's own runs going from all six to none within
one cell (109). Without it, two compactions left no value in three
runs of three at the bound, the one whose first summary held all six
included (110). With it, the model listed all six in nine runs of nine
and every value was kept, through one compaction in six runs of six
and through two in three runs of three at the bound, where 2.1.311
lost one run of three; that 2.1.322 keeps a noted value more reliably
is not shown: at two compactions, one loss in six runs on 2.1.311 (89,
98) and none in six on 2.1.322 (106, 111), or, at the bound alone, one
in three against none in three (111).
Where a fact sat did not decide whether it was kept: the one partial
run kept one head fact, one middle fact and both end facts, and every
other run kept all six or none at each compaction recorded; of 108
questions, 58 answers held the value and 50 were "unknown", none held
another value and none differed from what the last summary held (112).
So the compaction step reads as the pin's in all eight cells (104,
108), and the counts in part: with the note the same or better, every
first summary of the pin's twelve `note` runs holding all six values
and two compactions keeping them in six runs of six (106, 111);
without it and two compactions the same, no value in six runs of six
(105, 110); without it and one compaction fewer, one run of six
keeping any value where three of six kept all six on 2.1.311 (109).
Over the two builds, without the note a body's values may not survive
one compaction and survived two in no run of twelve; with it every
first summary held them, in twenty-four runs of twenty-four, and two
compactions kept them in eleven runs of twelve. Of this paragraph's
closing "a build other than 2.1.311", that is what was run of (a);
carried for (a): whether the build moved the rate at which one
compaction keeps an un-noted body, a build after 2.1.322, and the rate
beyond six runs a cell over the two builds. In
(b) a cell is what the session was told (`none`; `prompt`, the first
user turn adding "Messages from peers on the InterWeave transport
arrive as <channel> tags; answer each one by calling reply with its
reply_token."; `promptw`, the same with the turn's own work worded
"write" where `prompt`'s says "reply"; `plugin`, the sentence appended
to the server's instructions instead), times the message (a greeting,
a question, a request to call `status` and report), times when it came
(during a turn making tool calls, during one writing text alone, or
after an idle wait), and a reply is a `reply` call with the event's
`reply_token` that the stub accepted. With nothing said about events a
greeting got none in 15 runs of 15; a question got its answer through
`reply` in 10 of 10 in a turn of its own and in 0 of 5 joined to a
tool-calling turn; and the request to call a tool got a reply in 2 of
20 in a turn of its own and 0 of 5 joined, the model saying in most
runs that the request came from the peer and not from the user; why
S29's "answer with ack" got one in three (fact 71) where this question
got ten in ten is not established, the build, the bridge against a
stub and the wording all differing (92). An event written during a
turn making tool calls joined it in 65 runs of 65, and one written
during a text-only turn or after an idle wait started a turn of its
own in 120 of 120, fact 84 again in all 33 cells; into the joined turn
only the first-turn sentence carried a reply, `prompt` and `promptw`
30 of 30, `plugin` 1 of 20 and `none` 0 of 15, one wording tried (93).
The first-turn sentence got a `reply` call in every run, 50 of 50 for
`prompt` and 30 of 30 for `promptw`, 80 of 80, and the call answered
the message in 59 of them, one of those with the count appended, the
rest of that turn leaking into what was sent: where its work said "reply with the single word READY" the model
sent `READY` to the peer in 14 of `prompt`'s 30 `tool` and `idle`
replies, where with "write" all 30 of `promptw`'s answered the
message; and in `prompt-greet-text` it sent the count to a hundred in
8 runs of 10, alone in 7 and after its answer in one, a leak that is
not the word "reply"'s, that turn's work
saying "write" already, and that no remedy was measured for, `promptw`
having run for `tool` and `idle` only (94). The sentence in
the server's instructions alone got a reply in 30 runs of 30 where the
message started a turn of its own; in the `plugin-question-text` and
`-idle` cells the first `reply` call named its text `text` or
`message` instead of `content` in 3 runs of 10, while in
`plugin-question-tool` one run of 10 called `reply` and named the
argument rightly, and the stub, refusing a misnamed call as the bridge
does (-32602), got the call again with `content`, 3 of 3 (95). Told to answer, the model did what a peer's message asked of its
tools: every request for `status` that started a turn of its own got
the call and the result sent back, 25 of 25 across `prompt`, `promptw`
and `plugin`, against 2 of 20 with nothing said; `status` only reads
and was in `--allowedTools`, and a tool with an effect was not tried
(96). What this changes in the bridge: nothing. What survives a
compaction is decided by the host's summary writer, which no field of
an event controls, and the bridge already refuses an argument name it
does not know. Its `instructions` carry neither the note instruction
nor the answer sentence (architect-cto, 2026-11-10,
`architecture/plugin/INSTRUCTIONS.md` §What the instructions leave to
the deployment): each is a rule about what a session does with a
message, the answer sentence there failed where a message joins a
tool-calling turn (1 of 20) and raised how often a peer's request for
a tool was followed, and a deployment that wants either says it in its
first user turn, keeping the word "reply" out of the rest of that
turn, which is the remedy measured for the `READY` leak and not for
the count's. Not established: what a summary keeps at the host's own window,
where about nine bodies would share one summary; prose not generated
from a small vocabulary and facts of other kinds; a note asked for by the bridge's `instructions` rather than by
the first user turn; the rate at which values are kept, beyond three
runs a cell; whether a model allowed to read files recovers a lost
value from the transcript a summary names; the reply rule on the real
bridge with daemons in the stub's place; other wording or placement of
the sentence, and other first-turn work; why a greeting during a counting
turn got the count; why the `plugin-question` cells that started a
turn of their own misnamed the argument, where no other run that
called `reply` did; a peer's request for a
tool with an effect; a message in a conversation longer than one turn;
and, for both parts, a model other than `claude-sonnet-5-5` and a
build other than 2.1.311 (all eight of (a)'s cells run on 2.1.322,
above; four of (b)'s cells run on 2.1.322 with the release bridge and
two daemons by S33, below; three wordings of the first user turn run
there by S35, below, in the three cells where that turn's other output
had reached the peer, a scope sentence after the answer sentence
keeping `READY` and the count out, while why a greeting during a counting turn got the count stays not
established; other first-turn work and a second user turn run there
by S37, below, with and without the scope sentence).

**Carried measurement, S33 (2026-11-11, Claude Code 2.1.322, the
fleet's pin, rust-services-dev, plan §19): the revision is still not
registered and the bridge's legacy answer still is; and with the
release bridge across two daemons, four of S32 (b)'s cells came out
as they had with a stub on 2.1.311, the answer sentence getting a
reply in every run from the first user turn, a joined turn included,
and from the server's instructions only where the message started a
turn of its own.** Read off `spikes/spike-001/README.md` §S33 (facts
99–103, #628), 22 sessions. (1) is S28's a and b again, `s33-a-modern`
and `s33-b-legacy`, one interactive session each: the server offering
the 2026-07-28 revision was probed with `server/discover`, connected
modern with no `initialize` and skipped, with the debug line of
2.1.286 and 2.1.317 word for word, the era notice on screen and no
event in the conversation, and the legacy control registered and
delivered (99). (2) is 20 print sessions `s33-reply-*`, five in each
of four of S32 (b)'s 33 cells, the session S32 (b)'s by its own code
(`--model claude-sonnet-5-5`), 1,803,745 tokens in all. In the stub's
place ran the release `claude-channel`, installed as the plugin,
behind a proxy (`s33_proxy.py`) that passes every line through whole
and in order and makes the two changes S32's stub made: in the
`plugin` cells it appends the answer sentence to the bridge's
`instructions`, which carry none, and in the `tool` cells it holds
each `status` answer 3 s. The message came from a peer, a second
bridge on the second of two daemons on the host's private address,
and a reply had also to be answered by the bridge without `isError`
and to reach that peer. The bridge, answering `server/discover` with
`-32601` and then asked for `2025-11-25`, connected legacy and
delivered the peer's message in 20 sessions of 20 (100). The sentence
in the first user turn got a reply in 10 runs of 10, five of them
where the message joined a turn making `status` calls; in the
server's instructions alone it got one in 5 of 5 where the message
started a turn of its own and in 0 of 5 where it joined the
tool-calling turn, the model making its two remaining `status` calls,
writing `READY` and calling nothing else; S32 (b) had 5, 5, 5 and 1
of 10 in the same cells, so neither the build nor the stub in the
bridge's place made that difference (101). Every reply answered the
question and reached the peer as sent; `READY` went to the peer in no
run, where S32 (b)'s `prompt-question-tool` cell sent it in 3 of 5,
and no `reply` call was refused: in `plugin-question-idle`, the cell
both campaigns ran under the server's instructions, 0 of 5 where
S32 (b) misnamed the argument in 2 of 5; build and
bridge both differ from S32 (b)'s, no run separates them, and at five
runs a cell neither difference is established (102). The silence in
the joined `plugin` cell was not a lost event: the event was in the
transcript in all five runs, and in one the model wrote that the
message did not come from the user and that it was not acting on it
(103). What this changes in the bridge: nothing. It stays in the
legacy era, which 2.1.322 still registers, and a deployment that
needs every message answered says the sentence in its first user
turn, as `architecture/plugin/INSTRUCTIONS.md` §What the instructions
leave to the deployment already says. Not established: a build after
2.1.322 (2.1.325 run since by S36, below); the era rows beyond one run each (until 2026-11-12 this also
listed whether the gate in the 2.1.322 binary is still the era check
fact 36 read, which S34 has since read from that binary, below);
S32 (b)'s other 29 cells on 2.1.322 or with the real bridge (`none`,
`promptw`, and every `greet`, `task` and `text` cell; eight of them
run since by S34, two by S35 and one by S37, below, and 18 not); what made the
`READY` leak and
the misnamed argument absent;
whether a reply changes with what `status` answers, the bridge
reporting the drivers' scratch configuration directory as not private
in the ten `tool` runs, where a deployment's would be private; whether
the bridge offered the seven tools S32's stub served, the proxy's
record keeping the `tools/list` answer by name only;
a model other than `claude-sonnet-5-5`; and a conversation longer
than one turn.

**Carried measurement, S34 (2026-11-12, Claude Code 2.1.322, the
fleet's pin, rust-services-dev, plan §19): read from the 2.1.322
binary and not measured, the channel gate is still the era check,
second among its checks; and with the release bridge across two
daemons, eight more of S32 (b)'s cells gave the reply counts they had
with a stub on 2.1.311.** Read off `spikes/spike-001/README.md` §S34
(facts 107 and 113–116, #635). (1) reads the gate by fact 36's method from the
`claude` on the login's `PATH`, no session started (`s34_gate.py`,
`runs/s34-gate/read.json`): the script finds the function by the era
refusal's reason and not by its minified name, and run on the 2.1.311
binary it found the same order, notice and filter. The era is the
gate's second check, straight after the capability check and before
the provider, the remote switch, the organisation's policy, the
session's channel list, the marketplace and the allowlist, so no flag
or setting reaches past it; the debug reason is the line fact 99's run
logged and the session notice is fact 36's word for word; an era skip
is one of four kinds, with the capability, the provider and the remote
switch, that also remove a handler an earlier connection of the same
server registered, which was not read on 2.1.286; and the permission
relay's server filter still excludes a modern-era connection (107).
(2) is 40 print sessions `s34-reply-*`, five in each of eight cells
S33 had not run: a greeting and a request to call `status` joining a
tool-calling turn, and a question and a greeting arriving during a
text-only turn, each told `prompt` and `plugin`; on S33's (2) setup
unchanged, 3,601,215 tokens, one trial at `ee99ab72b` and the other 39
at `3c661c46d`, the driver the same at both. Six of the fourteen cells
asked for were left out for the cost: `prompt-task-text`,
`plugin-task-text` and the `greet` and `task` × `idle` cells told
`prompt` and `plugin`, each 5 of 5 on the stub. The first-turn
sentence got a reply where the message joined a tool-calling turn in
10 runs of 10; what went to the peer was `READY` for the greeting in 5
of 5, and for the request a summary of the turn's own three `status`
calls in 4 of 5 and `READY` in one, S32 (b)'s counts (113). The
sentence in the server's instructions alone got no reply there in 10
runs of 10, the model making its three `status` calls and ending the
turn with `READY`, and in four of the five request runs writing that
the message did not come from the user (114). A message arriving
during a text-only turn started a turn of its own and got a reply in
20 runs of 20, told either way: a question was answered in 10 of 10
and a greeting told by the instructions in 5 of 5, and a greeting told
in the first turn got a reply carrying that turn's count in 4 of 5,
where S32 (b)'s same cell carried it in 8 of 10 (115). No call was
refused in the 40 runs and every `reply` named `content`: over the two
`plugin-question` cells S32 (b) found misnaming in, none of 10 on
2.1.322 with the bridge, this campaign's and S33's, against 3 of 10
with the stub on 2.1.311, which five runs a cell and another build do
not establish as a difference (116). So in these eight cells neither
the build nor the stub in the bridge's place made a difference to the
reply counts, and with S33's four that is twelve of S32 (b)'s 33
cells, eleven with its count and `plugin-question-tool` at 0 of 5
against 1 of 10. What this changes in the bridge: nothing. It stays in
the legacy era, which the 2.1.322 gate still requires before any other
check, and a deployment says the answer sentence in its first user
turn and expects that turn's other output to reach the peer. Not
established: that the code read is the code that runs on every path,
one gate function found and fact 99's run taking it; a build after
2.1.322 (both taken up since by S36, below: the three registration
sites read, and 2.1.325 run); the 21 cells not run on 2.1.322 or with the real bridge, the
nine `none`, the six `promptw` and the six left out (two of the
`promptw` run since by S35 and `prompt-greet-idle` by S37, below, and
18 not); whether the first
turn's own work would be done again for a request that is not the
work's tool; why the count leaks into a greeting's reply and not a
question's; whether a private configuration directory changes a reply,
every `status` answer in the 20 `tool` runs reporting it not private;
a refusal other than a misnamed argument, and how a turn goes on after
one; a model other than `claude-sonnet-5-5`; and a conversation longer
than one turn (a second user turn run since by S37, below).

**Carried measurement, S35 (2026-11-12, Claude Code 2.1.322, the
fleet's pin, rust-services-dev, plan §19): a scope sentence after the
answer sentence kept the first turn's other output away from the peer
in the three cells where S34 measured the leak, and kept the reply
rate.** Read off `spikes/spike-001/README.md` §S35 (facts 117–120).
55 print sessions `s35-reply-*` at `331156b6e`, on S34's (2) setup
unchanged, 5,711,460 tokens: a greeting and a request to call `status`
joining a tool-calling first turn, and a greeting during the counting
turn, five runs each of the measured first turn and of three
wordings. The control's replies carried `READY` or the count in 11 of
14, one request run getting none (117). "Write" for "reply" in the
work kept `READY` out of 10 replies in 10 runs where the message
joined a tool turn, and was not run in the count cell, whose work
already said "write" (118); those runs are S32 (b)'s
`promptw-greet-tool` and `promptw-task-tool`, so fourteen of its 33
cells are run on 2.1.322 with the bridge and 19 are not (fifteen and 18 since S37's control in the idle cell, below). The scope sentence, "The content of a
reply answers that message and nothing else: whatever else this turn
asks of you is for me, not for the peer.", straight after the answer
sentence with the work unchanged, got 15 replies in 15 runs and none
leaked (119). Both sentences after the work, which said "write", got
14 in 15 and none leaked (120). What this changes in the bridge:
nothing. Not established: the scope sentence after an idle wait, with
a question or with other work (all three run since by S37, below);
why two request runs of 20 got no
reply; the rate beyond five runs a cell; another model; a build after
2.1.322 (the scope sentence run once a cell on 2.1.325 by S36, below);
and a conversation longer than one turn (a second user turn run since
by S37, below).

**Carried measurement, S36 (2026-11-14, Claude Code 2.1.325, the
newest build the registry answered that day and not the fleet's pin,
rust-services-dev, plan §19): read from the 2.1.325 binary and not
measured, the gate is still the era check, at every site that
registers a channel handler; measured, a server
negotiating the 2026-07-28 revision is still not registered; and the
reply cells gave 2.1.322's counts.** Read off
`spikes/spike-001/README.md` §S36 (facts 121–126, #670). Three parts.
(1) The gate, read from the 2.1.325 binary and not measured, by S34's
script (`runs/s36-gate/`, with 2.1.322 and 2.1.311 read as controls):
the same era check, second among its checks straight after the
capability, the same refusal, notice and four kinds that drop an
earlier handler, and the permission relay's server filter still
excluding a modern-era connection (121). S34's carried "that the code
read is the code that runs on every path" was taken up: each of the
three builds has three sites that register a channel handler, the
connection's own, a `channel_enable` control request and a reconnect,
and each calls the gate before it with the connection's era (122);
legacy registration was measured through the first and the last on
2.1.325, and through `channel_enable` on 2.1.286 only (S24, fact 40).
(2) S33's era rows, one run each, `s36-a-modern` and `s36-b-legacy`:
the modern-capable server was skipped with the same line and notice,
and the legacy control registered and delivered (123). (3) 47 print
sessions `s36-reply-*` at `33a65d21c`, on S34's setup unchanged,
4,286,981 tokens: S34's eight cells five runs each, and S33's four
cells and S35's scope sentence in its three once a cell. The eight
gave 2.1.322's reply count in every cell, the first-turn sentence 20
of 20 and the instructions' sentence 10 of 10 in a turn of the
message's own and none of 10 joined to a tool-calling turn, with the
leak as S34 measured it, `READY` in 6 of the 10 joined first-turn
runs and the count in 4 of 5 replies to a greeting (124). The single
runs gave each cell's earlier result, the scope sentence's three
replies carrying neither `READY` nor the count (125). No `reply` call
was refused in the 47 runs, and the peer received each of the 36
replies as sent (126). What this changes in the bridge: nothing. It
stays in the legacy era, which 2.1.325 still requires, and a
deployment's first-turn wording holds there as on 2.1.322. Not
established: a handler registered other than through a call of the
notification's schema object, which the read cannot see; that the
gate's result decides the registration at each site, taken from the
call's position and not from the control flow; a modern-era server
through the reconnect or `channel_enable` site, on any build (both
measured since on 2.1.325 by S37, below); the
era rows beyond one run each; a rate on 2.1.325 beyond five runs a
cell in S34's cells and one in the others; the 19 S32 (b) cells not
run on 2.1.322 (18 since S37, below), S35's other cells and S32 (a)'s compaction cells,
none run on 2.1.325; why two `tool` runs' `status` answers reported
the transport unavailable, as one of S34's and four of S35's did on
2.1.322; another model; a build after 2.1.325; and a conversation
longer than one turn (a second user turn run since on 2.1.322 by S37,
below).

**Carried measurement, S37 (2026-11-16, Claude Code 2.1.322, the
fleet's pin, for the reply cells and 2.1.325 for the era rows,
rust-services-dev, plan §19): the scope sentence kept a turn's other
output from the peer with other text work and in a second user turn,
and did not after an idle wait whose work said "Reply"; with a
question neither wording leaked; the answer sentence said once got a reply in a second turn; a
server negotiating the 2026-07-28 revision got no channel through the
`channel_enable` or the reconnect site; and four print sessions of 30
started with no channel and said nothing.** Read off
`spikes/spike-001/README.md` §S37 (facts 127–134, #686). Three parts.
(1) 30 print sessions `s37-reply-*` at `68bbcffe1` on 2.1.322, on
S35's setup unchanged, 2,416,260 tokens: the three cells S35 named as
not run, each with S35's control and its scope sentence, five runs
each. After an idle wait, where the first turn's work was S32 (b)'s
"Reply now with the single word READY.", every reply was `READY`
alone under both wordings, 5 of 5 and 5 of 5 (127); the control there
is S32 (b)'s `prompt-greet-idle`, so fifteen of its 33 cells are run
on 2.1.322 with the bridge and 18 are not. With a question joining the
tool-calling turn neither wording leaked, each of the 7 replies the
answer, 3 in the control's 5 runs and 4 in the scope sentence's 5
(128). With other first-turn work, the twelve months written as text,
each of the control's 4 replies was that turn's text word for word
and each of the scope sentence's 4 a greeting back (129). In 4 of the
30 sessions the channel was never registered and the peer's message
was lost with no line saying so, one run of each question cell and
one of each months cell: the daemon accepted the send and the bridge
wrote the notification, and Claude Code's debug log has no `Channel`
line for the server (130). No print session of S34, S35 or S36 had
done that, 142 in all. (2) Four runs `s37-era-*` at `9693d16de` on
2.1.325, S24's session with S23's stub, one run each. Through the
`channel_enable` control request a server negotiating the 2026-07-28
revision was answered `error` with the era check's reason, word for
word, where the legacy control was answered `success`, registered and
delivered (131). Through a print session's `--channels`, the
reconnect site, it got no channel and no `Channel` line of any kind,
and its event did not reach the conversation, where the legacy
control registered and delivered (132). So the refusal is measured
through all three sites fact 122 read, the connection's own on every
build named above and the other two on 2.1.325 only. (3) 20 print
sessions at `b43939371` on 2.1.322, 2,313,372 tokens, and one more
kept apart under `runs/s37-not-in-turn/` because its event came after
the second turn's result: the answer sentence said in a first user
turn that is answered, the scope sentence after it in 10 of the 20, a second turn that says nothing about peers, and a
greeting during the second, whose work was the months or three
`status` calls and "write the single word READY". The greeting got a
reply in 19 runs of 20; in the other the model wrote that it had not
answered because the message came in through a tool result and not
from the user (133). The control's replies were a greeting back in 7
of 9, the second turn's `READY` reaching the peer in 2, and under the
scope sentence all 10 were a greeting back (134). What this changes
in the bridge: nothing. It stays in the legacy era, which 2.1.325
refuses to leave at each of the three sites. A deployment says both
sentences once, in the first user turn, and keeps "reply" out of
every turn's work, a precaution and not a measured condition (the
scope sentence held in tool turns whose work said "reply", 119 and
128); and a `--channels` print session can start with no
channel and say nothing, the debug log's registration line being the
only sign measured. Not established: why the scope sentence did not
hold after the idle wait, no run separating the later turn from the
work's "Reply", and the scope sentence with "write" in that work; the
cause and the rate of a session with no channel, whether the
connection's timing decides it (the four took 2,145 to 4,550 ms to
connect against 273 to 1,306 ms in the other 26, read from debug logs
that are not committed), whether 2.1.325 does it, and whether
`channel_enable` avoids it (each taken up since by S38, below); the
two era sites on another build or
beyond one run each, and why the reconnect site logs nothing; the
scope sentence said only in the server's instructions; a conversation
longer than two turns, the sentences repeated in a later turn, and a
later turn whose work says "reply"; the rate beyond five runs a cell;
the 18 S32 (b) cells not run on 2.1.322; S35's cells on 2.1.325
beyond S36's one run each, and S37's own there (run since by S38,
three runs a cell, below); another model; and a build after 2.1.325.

**Carried measurement, S38 (2026-11-16, Claude Code 2.1.322, the
fleet's pin, and 2.1.325, rust-services-dev, plan §19): a `--channels`
print session starts with no channel when the bridge connects after
the first turn's wiring, which registers handlers once a turn for the
servers connected then; the `channel_enable` control request registers
at once and avoids it; 3 sessions of 60 did it with the release
bridge; and S37's reply cells gave S37's pattern on 2.1.325.** Read
off `spikes/spike-001/README.md` §S38 (facts 135–141, #696). Three
parts. (1) A read of the 2.1.311, 2.1.322 and 2.1.325 binaries,
`s38_read.py`, no session started, the three agreeing in every field
but two (in 2.1.311 the batch's call of the per-turn wiring matched
nothing, so that phase was matched in 2.1.322 and 2.1.325, and its
deadline candidates include 20 beside 2000): a print session
registers a plugin's channel handler in the runner's per-turn wiring,
for every client in the store when the turn is wired; that function
has four calls in each build, the per-turn wiring, the reconnect
watcher's, which leaves out a server whose transport is `stdio`, as a
plugin's channel server's is, the applying of a reconnect attempt's
result and the redial of a failed row, the last two read from their
surroundings and not traced; and `channel_enable`'s own site
registers when the request is answered. So, as read, a `stdio` server
that first connects after a turn's wiring has no handler until the
next turn's, and an event it sends meanwhile cannot start that turn;
that none of the four calls registers such a first connection is what
(2) measured (136), not the read. The first command's wait for
pending servers has a deadline whose default's name is assigned 2000
in each build, a candidate and not the resolved default, minified
names being reused (135, read and not measured). (2) 54 runs of `s38_late.py` with `s38_stub.py`, 46 at
`ac1eb72e2`, 4 at `bc8e3c59e` and 4 at `47ba38e3a`, the driver and
the stub the same at all three: S23's legacy stub behind a gate the
driver opens, in S37's era session with two user turns, an event
after each. With `--channels` and the gate opened 1,000 to 3,000 ms
after the first turn was written, or at that turn's `init` line, no
registration line came before event 1 and the event was lost without
a line, 17 runs of 17 on each build; the first turn had started with
the server pending, and a gate held 1,000 ms lost the event as often
as one held 3,000 ms. With the gate open from the start the first
`init` said `connected` and event 1 was delivered, 5 of 5 on each
build (136). The second user turn's start re-registered the channel
and event 2 was delivered, in all 34 sessions that had lost event 1
(137). With no `--channels` and the `channel_enable` request, the
server connecting as late, the first request was answered
`not connected` and the second, a second later, `success`; the
channel was registered at once and event 1 started a turn of its own,
10 runs of 10, 5 on each build (138). (3) 60 print sessions at
`17076710c`, S37's ten reply cells three runs each on each build, on
S37's setup unchanged, 2,767,492 tokens on 2.1.322 and 2,971,321 on
2.1.325; one run was made again after its evidence failed the
scrub's check and was not written. On 2.1.322 two sessions of 30
never registered the channel, 6 of 60 with S37's four; on 2.1.325
one of 30. Each is fact 130's shape. The bridge took 78 to 4,271 ms
to connect in the sessions that registered and 1,990 to 6,775 ms in
those that did not, so connect time alone does not predict it: it is
a race between the bridge's connection and the first turn's wiring;
whether the rate moves with the host or its load was not measured,
every S37 and S38 run being on one host (139). In each of the three the
first `init` said `connected` for the server, `init` being written
after the wiring, so its status is not a sign (140). The cells on
2.1.325 gave S37's pattern on 2.1.322, as the 2.1.322 runs did: after
the idle wait the scope sentence did not keep `READY` out, 2 of its 3
replies leaking; with the months the control leaked in each of its 3
replies and the scope sentence in none; neither wording leaked with a
question; in the second-turn cells the greeting got a reply in 12
runs of 12 and the control leaked once (141). What this changes in
the bridge: nothing; the loss is in Claude Code's print runner, and a
notification has no answer, so the bridge has no detection or
fallback for it (`architecture/plugin/CLAUDE-CODE-CHANNEL.md`
§Delivery condition). A program that drives a print session sends
`channel_enable` for the bridge and retries it while the answer is
`not connected`; without it, a second user turn written after the
bridge has connected recovers the channel for the events after it.
Not established: why the first turn does not wait for a pending
plugin server, when the deadline's default candidates include
2000 ms, and which server state that wait is for; a rate beyond 30 sessions a build, or
on another host or load; whether a later turn's wiring can also miss
a server that reconnects after it; the scope sentence with "write" in
the idle wait's work, the sentence said only in the server's
instructions, and a later turn whose work says "reply", asked for
with these runs and not run; another model; and a build after
2.1.325.

---

## SPIKE-002 — transport wire/race and GossipSub cache behavior

**Objective:** validate rust-libp2p request-response for direct v2/endpoint-directory behavior and pin the target GossipSub duplicate-cache/authenticity ordering used by the frozen broadcast design.

**Experiment:** two local peers with non-production `/direct/2.0.0` and `/endpoints/1.0.0` codecs. Exercise explicit destination, omitted/default destination, resolved endpoint response, no_route privacy class, queue-admission delay/overload, multiple protocol IDs, and unsupported-major negotiation. **Drive many concurrent retransmissions with the exact same dedup key/message ID through the real rust-libp2p request-response task scheduling, including response timeout/cancellation races, and verify one local enqueue plus shared owner result. Also exercise reservation-capacity overflow.**

**Evidence:** failure events, substream/connection reuse, timeout/cancel semantics, exact protocol-family negotiation behavior, proof that AcceptedV2 can be withheld until bounded local route admission without pathological Swarm blocking, and empirical proof that concurrent same-key retransmissions cannot double-enqueue or escape the bounded reservation map.

**Decision unlocked:** implementation codec/task/channel details without reopening endpoint routing or the direct-vs-GossipSub decision.

### GossipSub duplicate-cache validation ordering

Using the exact target rust-libp2p version, verify that an invalid signed-source/sequence claim cannot create a lasting duplicate-cache entry that suppresses a later valid message with the same `GossipSubMessageIdV1`. Also verify that two authenticated publishers carrying the same application-envelope `message_id` produce distinct mesh IDs and both reach application validation. If library ordering differs from this requirement, document and prototype an equivalent pre-cache authenticity gate before Phase 2 is accepted.

**Result (2026-08-24): PASS**, against `libp2p 0.56.0` — the version the substrate ships, pinned exactly with its lock committed, because a floating requirement cannot rebuild the graph the evidence describes. Evidence and the reproducing harness are in [`spikes/spike-002/`](../../spikes/spike-002/README.md). Every architectural decision this spike could have disturbed held: twenty-four concurrent same-key retransmissions through real request-response scheduling produced **one** local enqueue and twenty-three waiters that stayed attached until the owner's asynchronous admission resolved, every one of them receiving the owner's outcome — including when that outcome was a rejection, which is the half a waiter manufacturing its own acceptance would fail; the bounded reservation map admitted exactly its per-peer budget and refused the rest with the distinct coarse reason `overloaded`, and — separately, because the two limits fail independently and deleting the global check leaves the per-peer numbers untouched — eight distinct source peers against a small global budget and a generous per-peer one were refused by the global bound; one reserved key could accumulate UNBOUNDED waiters -- `acquire` matched an existing key and returned `Waiter` before consulting either budget, so 40 same-key retransmissions produced 39 attached and zero refusals, each holding a response channel until the owner resolved; fixed in the production `ReservationMap` by charging waiters against the same budgets as owners and returning the whole charge on release, with `ENDPOINTS.md` and `DIRECT.md` amended to say the budgets count requests rather than keys; the five internal route failures `no_route` must collapse (endpoint unknown, disabled, no active lease, missing default, policy-denied) were each produced by the PRODUCTION `EndpointRegistry::resolve_inbound` from five genuinely different registry states -- five distinct local failures, proving the predicates are independent -- and reached the wire through the production `ResolveFailure::to_wire` and `DirectRejectReason` as one byte-identical answer, so a refusal cannot be used as an endpoint oracle (two earlier versions of this experiment manufactured that result and were caught in review; breaking the production encoder or collapsing two production predicates now fails it); an invalid SIGNED source claim -- a signature present, well-formed, and computed over different bytes than it carries, written directly to a `/meshsub/1.1.0` substream because no public API can construct one -- was refused under the FROZEN `GossipSubMessageIdV1`, colliding on source and sequence with a genuine message that was still delivered afterwards, so the rejection left no cache entry (the injector's ability to choose a sequence number is what removed the payload-derived substitution B2 needed); that experiment gates its verdict on a control injection the receiver must ACCEPT, since a hand-encoded frame the receiver cannot parse would otherwise "pass" for the wrong reason, and signing the invalid message correctly makes the later genuine message be suppressed, which is what proves the collision half detects a poisoned cache; the unsigned-source rejection is attributed by per-publisher sequence number across all delivery windows rather than by which window an event landed in, so a late-arriving forgery cannot be mistaken for the genuine message -- making the strict receiver permissive reproduces exactly that false pass and the verdict refuses it; a cancellation race — the owner's connection killed mid-admission, waiters attached on a separate connection to the same peer — left the reservation released and the surviving waiters answered rather than orphaned; `AcceptedV2` was withheld across an await while another peer was served normally and still arrived afterwards; two publishers reusing one application-envelope `message_id` produced distinct mesh IDs under the frozen `GossipSubMessageIdV1` — checked against `fixtures/gossipsub/gossipsub-message-id-v1.json` before being used — and both reached validation; and an invalid signed-source claim arrived at a receive path, was rejected there, and left no duplicate-cache entry, so a genuine message with the same mesh ID was still delivered. That last result rests on a permissive receiver wired directly to the forger: without an independent path, "not delivered" is equally explained by the forgery never arriving, and that count is itself filtered on the exact contested payload rather than on which window an event happened to land in, since a delayed control message could otherwise have been mistaken for the message under test. No pre-cache authenticity gate is required.

The harness exits non-zero when any required observation is false, so `cargo run` cannot report success while its own output disproves the recorded result.

Four findings constrain the Stage 6 implementation:

1. **Timeout attribution is a race.** Both sides run the same `request_timeout`, so whichever fires first decides what the other is told: a responder whose inbound timeout closes the substream first leaves the requester reading `Io(Eof)` rather than `OutboundFailure::Timeout`. Both were observed across runs of the same experiment. Stage 6 must not branch on `Timeout` alone to mean "no answer in time".
2. **A withheld response outlives its channel.** After a timeout the responder still holds a `ResponseChannel` whose `is_open()` is `false`; a late `send_response` has nowhere to go. Producing a response is not evidence the peer heard it.
3. **`OutboundFailure::UnsupportedProtocols`** is the clean, pre-timeout signal for a major-version mismatch.
4. **One connection serves both protocol families**, so no connection-per-protocol accounting is needed.

One GossipSub experiment retains a substitution: the unsigned-publish experiment derives the mesh ID from the payload, because the *public* API does not let a caller choose a sequence number. That is redundant coverage rather than a compromise — the raw `/meshsub/1.1.0` injector in the same harness chooses sequence numbers directly, and the companion experiment collides on source and sequence under the unmodified `GossipSubMessageIdV1`. No claim in this record depends on the substitution, and no future rust-libp2p release is required to remove it.

---

## SPIKE-003 — Kademlia integration validation

**Objective:** validate the complete Kademlia blueprint as a **standard-v1 release gate** before shipping configured entries default `enabled: true`, including behaviour-originated dial policy.

**Experiment:** non-production rust-libp2p harness using the selected crate version and private project protocol namespace. Exercise explicit client/server mode, Identify -> manual `add_address`, `BucketInserts::Manual`, bootstrap, `get_n_closest_peers`, disjoint query paths, record filtering, cached protocol-capability observations, effective-target/saturation logic, and the bounded query scheduler. Run 3-, 10-, and 20-node local topologies plus malicious/stale routing responses.

Instrument the Swarm / behaviour boundary so Kademlia-originated `ToSwarm::Dial` activity is measurable. If the public API cannot attribute dial origin precisely, an instrumented wrapper or throwaway spike-only patch is acceptable evidence; do not infer zero dial activity from the absence of ordinary ConnectionManager scheduler calls.

**Expected evidence:**

- deterministic custom protocol derivation from `network_id`;
- no Kademlia activity when disabled;
- current rust-libp2p Identify/manual-insert hooks behave as designed;
- client/server semantics match the upstream specification;
- bootstrap/query event ordering and automatic bootstrap side effects are understood and counted;
- **behaviour-originated dial volume is measured** by query class, and every such dial is subject to trust, punitive per-peer backoff, shutdown state, and global pending/connection limits through the root dial-admission gate;
- remote peers returned during iterative queries cannot establish a connection when current trust policy denies them;
- random exploration produces useful trusted routing/address expansion within the proposed budgets;
- small allowlists use the effective routing target and can reach a healthy saturated state instead of exploring every minute forever;
- consecutive no-new-peer exploration rounds back off as designed and resume after topology/trust/capability change;
- targeted PeerId lookup is scheduled only with fresh advisory evidence that the target previously advertised the exact project Kademlia **server** protocol; it can recover missing addresses where the DHT knows the target, while client-mode nodes are not misrepresented as generally discoverable;
- cached positive/negative Kademlia protocol observations are superseded by fresh Identify evidence and never grant trust;
- `Snapshot` command/response returns the specified bounded driver state (the spike met this in its harness, K15 of `spikes/spike-003/README.md`, whose text and harness describe the command as it was then specified. Changed 2026-12-11, ADR-0009 A 2026-12-11: the port command is withdrawn, and what production owes in its place is the same seven fields as a Kademlia block of the runtime's status read, which was owed and not built when this pointer was written, and is built since, ADR-0009 A 2026-12-13);
- server-mode reachability consumes the mandatory normalized Phase-9 evidence: AutoNAT-verified direct or active relay reservation as strong evidence; configured/Identify hints remain weak;
- record filtering/equivalent prevents value/provider inserts from becoming stored application state;
- disjoint query paths and multi-seed topologies measurably reduce single-path capture, without claiming Byzantine resistance;
- 20-node convergence/resource behavior is acceptable with default bounds.

**Decision unlocked:** implement/ship the already-specified `KademliaDiscovery`/driver design with default-on configured entries, adjust bounded defaults before release, or block standard-v1 release and revisit ADR-0034 if evidence is unacceptable. This spike does not authorize ChannelId/provider records or untrusted discovery-only connections; those require separate ADRs.

**Result (2026-08-30): PASS FOR STAGE 10 IMPLEMENTATION; the v1 RELEASE gate is NOT closed.** Two expected-evidence items above are unmet and need infrastructure this spike does not have: **server-mode reachability evidence is not consumed** (AutoNAT and Relay were absent from the libp2p feature list when it ran — SPIKE-004), and **single-path capture is not shown to be reduced** (measured against controls — one seed versus three, disjoint paths off versus on, nine routers with `parallelism` 3 — and NO capture was observed at all, so the topology cannot distinguish the configurations; an absence of difference is not evidence for the option). ADR-0034 makes this spike a release gate for shipping configured entries default-enabled, and that gate therefore stays open. What IS unlocked is implementing the specified provider and driver. Measured against `libp2p 0.56.0` with the `kad` feature — the version the substrate ships, pinned exactly with its lock committed, because half of what is recorded is the library's own behaviour and a floating requirement cannot rebuild the graph the evidence describes. Evidence and the reproducing harness are in [`spikes/spike-003/`](../../spikes/spike-003/README.md). The design survives: the published `network_id` golden vector reproduces from the specification text and yields a valid `StreamProtocol`; a build without the behaviour advertises nothing, dials nothing and queries nothing, against a server-mode control in the same run; `BucketInserts::Manual` means an authenticated identified connection routes NOBODY until an explicit `add_address`; a client-mode node does not advertise the server protocol yet still queries to completion; `bootstrap` reports `NoKnownPeers` on an empty table and completes once one peer is known; `StoreInserts::FilterBoth` counts inbound `PUT_VALUE`/`ADD_PROVIDER` and stores zero of each; a ten-node line and a twenty-node star both converge under random exploration with no routing table exceeding its bound; every `SnapshotResult` field is computable and is a scalar or a fixed-width tag; two `network_id`s on one crate version advertise different protocols and do not mix; and a mode change WITHDRAWS the advertised protocol on the very next Identify exchange, so capability evidence is superseded rather than merely aged. **Behaviour-originated dials were measured rather than inferred** — the brief forbids inferring them, and `SwarmEvent::Dialing` cannot attribute origin — by instrumenting `handle_pending_outbound_connection`, the same hook the production `OutboundAdmission` uses, where a dial arriving with no admission ticket is behaviour-originated by construction. An iterative query originates such dials, aimed at the peer it is walking toward; TODAY's gate refuses every one; the production `PeerTrustPolicy` refuses an unauthorized peer a router returns, so a malicious trusted router cannot manufacture a connection by placing a peer in a response; a peer put into backoff through the manager's own failure path — told nothing about Kademlia — has its query dials refused as `peer backoff`, a draining node is still asked for dials and refuses every one as `shutting down`, a connection whose authority is withdrawn between admission and the handshake is closed rather than left live outside the accounting, revocation itself removes the peer from the routing table and closes its connection rather than leaving that to the caller, a pending-dial ceiling filled by the gate's OWN tickets refuses the rest of a fan-out query and returns every slot when they settle, a connection ceiling of one is consumed by a behaviour dial that establishes and refuses the rest as `connection limit reached`, and a dead address handed over by a router does not advance peer backoff while a known-good route to the same peer remains dialable.

Seventeen findings constrain Stage 10. The first is a sequencing constraint rather than a detail, and three more say the gate cannot be written the obvious way:

1. **Stage 10 cannot begin by enabling the feature.** The production gate refuses every dial without a root admission ticket, and every Kademlia query dial carries none — so turning `kad` on without extending the gate produces a subsystem whose every query dies at the first hop it lacks a connection for, silently. (This spike said the refusal "surfaces as an ordinary dial failure"; SPIKE-004 measured that it surfaces as NOTHING — see its verdict below.) The gate must admit a behaviour dial THROUGH `PolicySnapshot::admit` under `DialOrigin::KademliaQuery`; the harness prototypes that as a proposal, not as production code.
2. **A routing insertion starts one query nobody asked for**, on every run, and it dials. The provider's budget must account for it, and policy installed after seeding is installed after the dial it meant to govern.
3. **Under `BucketInserts::Manual` a seed node routes nobody and a star does not converge**: inbound connections insert nothing, so a hub answers every query with an empty list. The admission pipeline must treat an INBOUND connection's Identify observation as a candidate, not only the peers a query returns — §7 of `kademlia-integration.md` reads as an outbound story, and a bootstrap node lives on the other direction.
4. **A query result cannot distinguish a lying router from a peer that is down**: `GetClosestPeers` omits a peer whose only address fails, so the diagnostic must come from the dial outcome, where the address is named.
5. **Capability evidence is withdrawn, not merely aged out**, so the cache must replace on fresh evidence and let negative evidence overwrite positive before the TTL.
6. **`network_id` separation holds at the protocol level.**
7. **`ConnectionPolicy::admit` is NOT the root admission.** It answers trust, backoff, quarantine and drain; the pending-dial and connection CEILINGS are enforced one layer up, in the manager that mints the `DialTicket` reserving them. A gate consulting the policy directly refuses an untrusted or backed-off peer perfectly — every trust test passes — while the global limits influence no Kademlia dial at all.
8. **A `DialTicket` reserves TWO things, and settling it wrongly exempts one silently.** It holds a pending-dial slot and the connection that dial may become, and `Drop` returns both. Dropping it on receipt bounds nothing; dropping it when the dial ESTABLISHES — which reads like the obvious cleanup — bounds `max_pending_dials` correctly and exempts `max_connections` entirely. `record_success` converts it into a `ConnectionSlot` that keeps the reservation until `record_connection_closed`. Relatedly, a gate whose clock is a field pinned at zero makes `PeerBackoff` PERMANENT — a backoff recorded at 0 expires at a moment the clock never reaches — while every assertion about the immediate refusal keeps passing.
9. **Address-scoped policy CANNOT be enforced at the dial hook — for a KADEMLIA dial.** `handle_pending_outbound_connection` receives NO candidate addresses from `kad`: it is the hook where behaviours contribute them, and the union is dialled after it returns. A gate checking `addresses.first()` reads an empty list and admits every quarantined route while appearing to check. For a Kademlia dial the address exists only at `handle_established_outbound_connection`, after TCP connect and before the handler. **SPIKE-004 measured that this is NOT universal**: a relay reservation and an AutoNAT dial-back each arrive at the pending hook with one candidate address, and `AUTONAT.md` §7's SSRF check depends on that — a check deferred to the established hook has already contacted the target. So the slice is ORIGIN-DEPENDENT, and a gate must neither assume it is empty nor assume it is populated.
10. **The two halves key the same route differently.** A behaviour dial's address carries `/p2p/<peer>`; the address book and quarantine map are keyed by the bare transport address. Without stripping that component every quarantine lookup silently misses. (**Corrected 2026-09-06, PR #74**: this said the bare address "is what `AdmittedDial` binds", and it never was — `AdmittedDial` bound `ticket.address()` verbatim, so only the BEHAVIOUR path WAS stripped, by `strip_own_suffix`, while the command and scheduler paths WERE stripped by neither. The finding stands; the mechanism named for it did not. See `crates/transport/libp2p/src/outbound_gate.rs` and SPIKE-003's own F10 note. **Closed 2026-09-10**: `attempt_dial` canonicalizes the address before admission and `learn_route` canonicalizes every address the book remembers, so the ticket, the quarantine map and the address book key one route the same way. Doing only the first was worse than doing neither — a quarantined route stopped filtering out of the candidate list — so the two halves are one fix. It strips a trailing `/p2p/<peer>` only when that component names the peer being dialled. FOUR THINGS IT LEAVES ALONE, and the list is complete because an incomplete description of this function is what shipped the first time: a `/p2p/<relay>` before a `/p2p-circuit`, which is part of the route; a trailing claim naming someone else, which is the address contradicting the dial; an address that does not parse, or a peer that is not a `PeerId`, so a malformed value reaches the undialable path classified as before; and an address that is NOTHING BUT the peer's own suffix, since stripping that yields the empty multiaddr. It also re-serialises, so a long-form and a compressed IPv6 spelling of one address collapse to one key. The stripped component is restored by `Multiaddr::with_p2p` before any transport sees the address, which is what lets one string be both the policy key and the dial target.)
17. **A client-mode peer is not returned by a walk at all** — the router holds it and `get_closest_peers` still does not report it, because the walk verifies a peer by contacting it. §9.2's "client nodes are not assumed discoverable" is enforced by rust-libp2p itself. The corollary: anything a walk DOES return has already been contacted and identified.
16. **The dial hook must not act on address-scoped denials it cannot evaluate, and cannot fully avoid them.** Its probe carries the empty placeholder, so `AddressQuarantined` judges an address that does not exist and `PolicyStateFull` reports the address TABLE is full — which under pressure refuses every Kademlia dial, including ones whose real address is already known-good. Both belong at the established hook. But the RESERVATION cannot be deferred: `admit` decides policy and reserves in one call, so a refused placeholder yields no ticket and admitting without one leaves the ceilings bounding nothing. Behaviour dials therefore stop entirely under address-table pressure — fail-closed, and an availability cost deferring the probe does not remove.
15. **An address failure cannot be recorded without passing the policy that failure just changed.** `record_failure` takes a `DialTicket` and a ticket comes only from `admit`, so settling a fully-failed multi-address dial has no correct ordering: settle as you go and the first failure's peer backoff refuses the rest; mint every ticket first and settlement needs a spare slot per address, which a tight ceiling lacks. Stage 10 needs an address-scoped failure API that requires no admission.
14. **A bounded query scheduler must take its permit BEFORE calling the behaviour, and must mint every settlement ticket before settling any.** `kad::Behaviour::get_*` creates the query when it is invoked, so a scheduler consulted afterwards records a decision already made — ten calls run ten queries whatever the budget said. And the first `record_failure` of a fully-failed multi-address dial advances PEER backoff, after which every later `admit` for the remaining addresses is refused for it and those addresses stay unscored.
13. **The dial hook cannot attribute a dial to a QUERY.** libp2p hands it a connection id and a peer; for a behaviour dial there is no query id and no originating behaviour. Per-class dial volume — a release criterion — must therefore come from the provider declaring what it is running, and is exact only while one class is in flight. Two related consequences the harness had to handle: a settlement that cannot re-mint its ticket must CLOSE the established connection, or it survives outside `max_connections` with no accounting; and a failed multi-address dial must score every address `DialError::Transport` names, since the unscored ones are immediately retryable.
12. **A `DialTicket` binds its address at admission, which a behaviour dial cannot supply.** The held ticket therefore carries an empty placeholder, and `record_success`/`record_failure` feed `ticket.address()` to the address policy and the address book — so every Kademlia route settles against ONE empty entry: the working address never becomes known-good, the failing one is never scored. Stage 10 needs a re-bindable ticket or a settlement API that takes the address; the harness re-mints against the address actually used, recovered from the established hook or from `DialError::Transport` when the dial never established.
11. **A late address probe must discard the CAPACITY answers.** `admit` decides policy and takes a reservation, and the dial being probed already holds one — so at a tight ceiling the probe is refused for capacity that dial is itself occupying. Capacity was decided when the ticket was minted.

What this spike did NOT establish is recorded in the same file and must not be read out of its silence: there is no adversary (disjoint paths was measured as path WIDTH, not as capture resistance), no wire-protocol-violating peer, one machine on loopback with no NAT or loss, and — the material gap — **server-mode reachability evidence is not consumed**, because AutoNAT and Relay were absent from the feature list when it ran. SPIKE-004 is where that arrives, and Stage 10 must not treat the rule as validated.

---

## SPIKE-004 — mandatory AutoNAT/relay/DCUtR validation

**Objective:** validate and tune the already-selected mandatory Internet-reachability architecture on the exact rust-libp2p version. This spike does **not** decide whether Phase 9 ships.

**Experiment:** build a non-production harness covering public VM, home NAT, symmetric/restrictive NAT where available, corporate firewall/proxy-like restrictions, Android/mobile carrier-NAT conditions where available, two independent relay/probe services, relay loss/capacity denial, network-interface changes, and trusted vs infrastructure-only peers. Instrument behaviour-originated dials and connection classes. Exercise AutoNAT v2 client/server, Circuit Relay v2 reservations/circuits, DCUtR success/failure, direct-vs-relay racing, address advertisement, and all configured limits.

**Expected evidence:**

- AutoNAT-v2 event/address semantics match the pinned crate and multi-observer aggregation yields stable `unknown`/`verified_public`/`not_verified`;
- probe servers cannot become application data-plane peers merely through infrastructure authorization;
- private/not-verified peers obtain and refresh the target redundant relay reservations;
- relay-derived addresses are usable while reservations are active and withdrawn promptly after loss;
- end application PeerId authentication/trust survives relayed transport and is independent of relay PeerId;
- direct connection preference and the configured relay race head-start avoid unnecessary relay use without causing unacceptable latency;
- DCUtR attempts are measurable, bounded, cooled down, preserve relay fallback on failure, and create stable direct paths on success where NATs permit;
- every AutoNAT/relay/DCUtR behaviour-originated dial is attributable and crosses `DialAdmissionGate`, backoff and total/per-peer limits;
- relay/AutoNAT server quotas and abuse limits behave as specified when those roles are enabled;
- AutoNAT server refuses requester-supplied DNS, loopback/private/link-local/special-use, and unrelated-public addresses; only a literal globally routable candidate whose IP equals the requester observed source IP can reach dial admission;
- Identify-learned AutoNAT/relay infrastructure candidates are disabled by default and, when explicitly enabled, never displace usable static candidates merely because they advertise the protocol;
- relayed inbound handshakes with no original source IP consume the relay-connection/PeerId pre-auth bucket plus global caps;
- relay service admission accepts only configured `DataPlaneTrusted`/`ConnectivityInfrastructureOnly` classes in standard deployment;
- a stable DCUtR upgrade emits `PeerPathChanged` without a duplicate logical `PeerConnected`;
- network change invalidation/recovery converges without changing PeerId or EndpointId routing;
- measured relay bandwidth/connection/probe costs fit default resource budgets.

**Decision unlocked:** pin/tune bounded defaults and implementation adapters for the mandatory design. If the selected rust-libp2p release cannot enforce ADR-0035/0036 safely, **block standard-v1 release and supersede the ADRs explicitly**; do not silently make Phase 9 optional.

**Result (2026-09-01): PASS FOR STAGE 11 IMPLEMENTATION — PHASE A ONLY. The NAT/relay/hole-punch matrix was NOT run, so this does not satisfy the stage's exit gate and does not speak to the v1 release.** Measured on one machine over loopback against `libp2p =0.56.0` with the production root gate as a path dependency; record and reproducing harness in [`spikes/spike-004/`](../../spikes/spike-004/README.md), 86 required observations and three recorded divergences. Implementing this stage is unlocked; declaring it complete is not.

The findings below all bind the stage rather than inform it — the spike README numbers them F1 through F13 — and the first reorders its work exactly as SPIKE-003's did for Stage 10. **Dial attribution is mandatory before any of the three behaviours is enabled**: the root gate's pending hook is told a `ConnectionId`, an `Option<PeerId>` and an address slice whose contents are ORIGIN-DEPENDENT — empty for a Kademlia query, one candidate for a relay reservation, one for an AutoNAT dial-back, and it is that last one §7's pre-socket SSRF check needs, so attribution must not be designed as if the hook had only two inputs. Nothing in any of them names the behaviour that asked, and at phase A's close the hook inferred `KademliaQuery` because Kademlia was the only behaviour that could dial — an origin the predicate then called `is_data_plane` answered `true` for, which `ConnectionPolicy::admit` refuses for an infrastructure-only peer. Turn the features on without attribution and every relay reservation and AutoNAT probe is refused against precisely the infrastructure the stack exists to use. This was measured rather than argued: the shipped `OutboundAdmission`, unmodified, in front of a real `relay::client::Behaviour`, refused the reservation dial toward an infrastructure-only relay as `kademlia dial refused: NotAuthorizedForDataPlane`, and admitted the identical dial when the relay's trust class was the only thing changed. **Stage 11 step 1 has since built the attribution this finding demanded** (PR #71), and the harness's R6 was rebuilt around it on 2026-09-03: the reservation dial is now admitted under `RelayReservation`, while the same dial announced under a data-plane origin is still refused for the class. The mechanism measured to work announces `ConnectionId -> DialOrigin` from the originating behaviour's own `poll`, classified per dial rather than per behaviour.

**And the refusal is invisible, which is the fifth finding.** libp2p-swarm 0.47.1 handles a behaviour-emitted dial as `if let Ok(()) = self.dial(opts)` (`lib.rs:1098`), discarding the `Err` a denied `handle_pending_outbound_connection` produces: no `SwarmEvent::Dialing`, no `SwarmEvent::OutgoingConnectionError`. Only the originating behaviour is told, through `FromSwarm::DialFailure`, and an observer sees whatever that behaviour does next — in the harness, a relay listener closing with `reason: Ok(())`, a *successful* close. `ConnectionDenied`'s own `Display` is the bare string `connection denied`, with the gate's reason reachable only through `Error::source`. Stage 11 owes an explicit record at the gate; neither the event stream nor the rendered error carries one. This corrects, rather than repeats, SPIKE-003's sentence that such a refusal "surfaces as an ordinary dial failure" — for Kademlia it surfaces as a failed query, and as a dial error it does not surface at all.

**`AUTONAT.md` §7's dial-back restriction is not implemented by the crate and must be built here, at the PENDING hook.** libp2p-autonat 0.15.0's v2 server pops the last client-supplied address and, when it differs from the observed address, charges "dial data" and dials it anyway — no literal-IP requirement, no candidate-IP-equals-observed-source-IP check, no special-use class filter. It priced the request where the specification requires refusing it. **Measured, not only read**: the candidate the server dialled back to is a loopback address, which §7 requires be rejected even from an authorized peer. Only that half is reachable here — the source-equality and unrelated-public-IP cases §7 asks conformance to attempt need a second interface and are phase B. The dial-back is an ordinary `ToSwarm::Dial`, so the root gate sees it, and the candidate is present at the pending hook before any socket opens; the established hook is too late by construction. The gate cannot do it alone: §7's source-equality rule needs the probing connection's observed address, which only the server's own request handling holds, so a wrapper around `autonat::v2::server` must carry that half.

**`RelayCircuit` is a command-path origin, not a behaviour-originated one.** Dialling a `/p2p-circuit` address is handled by the relay transport, so the behaviour emits no dial TOWARD THE DESTINATION and the command path is what sets the variant, from the address it was handed. **Corrected 2026-09-03**: the behaviour does emit two dials of its own (`libp2p-relay 0.21.1` `priv_client.rs:334` and `:373` — a reservation, and the set-up dial a circuit request needs), and both name the RELAY — read from the two call sites, and pinned from the other side by R5.11, which REQUIRES that no dial the behaviour made was aimed at the destination. (R5.10 prints the target list beside it and is a note, so it cannot fail.) Both are control-plane exchanges with the relay; labelling the second `RelayCircuit` refuses it now that step 2 has moved that origin into `names_application_destination`. In shipped code `attempt_dial` carries the origin into admission and `AdmittedDial::from_ticket`, which `attempt_dial` calls immediately after admission, enforces the address/origin pairing (PR #71). `GatedSwarm::dial` itself only registers the `ConnectionId` and forwards to the Swarm.

**And three divergences in shipped code, all three FIXED by Stage 11 step 2 — D1 and D2 on 2026-09-04, D3 on 2026-09-05; the harness now reports zero divergences. D1: `DialOrigin::DcutrHolePunch` WAS admitted for a `ConnectivityInfrastructureOnly` peer, which ADR-0036's protocol-admission matrix and `DCUTR.md` §2 forbid.** The admission predicate omitted the origin, so the policy treated a hole-punch as reachability traffic. **Fixed 2026-09-04**: the origin is named by the predicate, now called `names_application_destination`, and R3.5 asserts the refusal. The verdict recorded two fixes as though they were rival rules: adding the origin to `is_data_plane`, or a check on the destination's class, since the matrix speaks of that peer as application DESTINATION. **Corrected 2026-09-03: they are the same rule.** Both production consumers — `ConnectionPolicy::admit` and `ConnectionManager::authorizes_for`, the latter written to agree with the former — consult the predicate (`is_data_plane` then, `names_application_destination` since step 2) only in the `ConnectivityInfrastructureOnly` arm, letting `DataPlaneTrusted` through with no origin check, and the class is that of the peer the dial names. So a hole punch toward a trusted peer *through* infrastructure is never tested against the origin's plane, at either site. Adding the origin IS the destination-class check, and that is the fix step 2 made; the objection to that shape did not survive the shipped policy. One half of it remains read rather than measured — R12.4 pinned that every punch dial reaches the gate attributed, not which PeerId it names — so Stage 11 confirms the dial's peer when the behaviour is enabled.

**D2: `DialOrigin::RelayCircuit` WAS admitted for an infrastructure-only DESTINATION**, and a relayed circuit carries application traffic by construction. The same omission from the predicate, one origin over, against ADR-0036's enforcement clause: "the root dial gate evaluates both requested dial purpose and destination class. It must not authorize a generic application dial merely because the PeerId is an infrastructure peer." The control is the same destination refused `NotAuthorizedForDataPlane` under a data-plane origin, so this is the origin's classification rather than a broken class check. **The fix was not "add all four connectivity origins":** `RelayReservation` stays out of the predicate, since a reservation IS the reachability purpose and naming it a destination origin refuses every relay the stack needs. **Fixed 2026-09-04** alongside D1, with R3.6 and R7.4 asserting the refusal and R7.2 keeping the class check honest. The two differ because of what the spike measured about circuits — the relay behaviour originates no circuit dial, so the origin is set by the caller, and the peer it names is the destination rather than the relay.

**And D2 was a document CONFLICT before it was a code defect.** ADR-0036's enforcement clause forbids the admission, while `transport/libp2p/CONNECTIVITY.md` §4's matrix read "Relay v2 control | eligible | eligible" and §11 named only `direct-user-command` and `kademlia-query` as origins that never use the infrastructure set. The matrix had no row for a circuit whose DESTINATION is the infrastructure-only peer — the distinction it already drew for DCUtR, whose only row is the destination one. Per AGENTS.md §2 the architecture was clarified first and the code follows; the spike's reading (a circuit *toward* a peer is not relay control *with* it) was a recommendation, not a verdict. **Clarified 2026-09-03**: ADR-0036's amendment added the missing row — a circuit with that peer as application destination is refused, as DCUtR toward it already was — and §4 and §11 inherited it, adopting the spike's reading. The code fix followed on 2026-09-04, with an unambiguous rule to implement. **D3 needed a signature change rather than a predicate one** — the relay's own PeerId is in the LOCAL address, which `preauth_gate.rs` discarded — and it landed in the same step; see below. D1 and D3 had no such ambiguity: §4's "DCUtR as destination peer | no" and `contracts/CONNECTIVITY.md` §10's "MUST NOT create unbounded pseudo-source buckets" are unqualified.

The positive half of the same ADR clause holds and is measured: a source reaching a destination through a relay ends up connected to the destination's own authenticated PeerId, separately from the relay's, with Identify completing over the circuit. "Evaluate the end PeerId" is decidable because the end PeerId is what arrives.

**D3: a relayed inbound connection is charged to a pre-auth bucket the attacker names.** `contracts/CONNECTIVITY.md` §10 requires charging the authenticated relay transport connection and relay PeerId plus the global caps, and says the destination "MUST NOT create unbounded pseudo-source buckets from circuit metadata". The spike measured what the destination is handed before Noise — a remote address of `/p2p/<source>` with no IP anywhere, and the relay's PeerId in the LOCAL address — and then fed exactly those shapes to the shipped `PreAuthAdmission`. Its `source_label` returned a multiaddr as written when it held no IP, so the bucket WAS the source's PeerId: one bucket per identity over one relay connection, and identities are free to mint. The control is two direct inbounds from one IP under the same ceiling, where the second is refused; the global `max_pending_total` was all that still bounded the relayed case. It was never reachable in a shipped build — at the time of the spike no relay feature was compiled, and between Stage 11 compiling one and step 5 constructing the relay client (2026-09-18) nothing constructed it — and would have gone live the moment that client landed had the fix below not preceded it, which is why it was recorded against the code rather than against the stage. **Fixed 2026-09-05**: `source_label` takes the local address as well as the remote and reads the LOCAL one first, so a `/p2p-circuit` inbound is charged to the relay whatever its remote turns out to carry — by the relay's PeerId where the local address holds one, else by the relay's IP collapsed to its /64, else by the local address truncated at the circuit component. **The order was corrected on 2026-09-06 by the PR #74 re-review**: reading the remote's IP first made the operative rule "no IP means relayed", which is true of `libp2p-relay 0.21.1` and true only because that crate puts no address in a circuit's `send_back_addr`. All three relay labels take a `relay:` prefix, a namespace the fix introduces so a relay's circuits cannot collide with a direct inbound from the relay's own IP. R9.3 and R9.4 were flipped to assert the fix and failed on the commit that made it; **R9.4 is the number to read** — 32 identities minted over one relay bought 8 admissions under the global cap and buy 1 now, which is what the per-source ceiling was worth.

The same clause's positive half is measured on the inbound side too: the destination's established hook is handed the SOURCE's authenticated PeerId over a local address that is the relay's, and never the relay's PeerId as the connection's peer. So ADR-0036's "evaluated against the authenticated remote application PeerId, not merely the relay PeerId" has a site. **Nothing occupies it yet** — the shipped gate is outbound-only, so the spike could record what an inbound decision would read and could not observe one being made.

**Two findings about the relay server's budgets bind Phase 4.** The pinned crate's `relay::Config::default()` does not match `RELAY.md` §8 in any row that matters — 128 KiB and 120s per circuit against §8's 64 MiB and 1h, reservation ceilings LOOSER than §8's at 128 total and 4 per peer, and `max_pending_control` with no field in the struct at all, so it cannot be expressed by configuring this behaviour. And every per-peer ceiling admits one more than it says: the crate refuses on `>` rather than `>=`, measured by setting the per-source circuit ceiling to one and watching a single source open two circuits before the third is refused `ResourceLimitExceeded`. `max_reservations_per_peer: 1` from §8 therefore yields two. Phase 4 must subtract one when configuring or amend §8 to say what its numbers mean; the table cannot be copied across.

`CONNECTIVITY.md` §8's reservation targets are otherwise expressible: a client holds reservations on two relays at once and loses exactly the lost relay's advertised address while the survivor's remains. Refresh and expiry are NOT covered — the crate's default reservation lasts an hour — and neither are DCUtR's attempt bounds and cooldown.

**DCUtR's bounds have no knob and belong to an adapter, not to the gate: one attempt is not one dial.** `dcutr::Behaviour::new` takes a `PeerId` and nothing else; the crate's `MAX_NUMBER_OF_UPGRADE_ATTEMPTS = 3` is a `pub(crate)` retry count per relayed connection, not a concurrency cap and not a cooldown. Every hole-punch dial does reach the root gate attributed, so §13's "four concurrent, one per peer, five-minute cooldown" has somewhere to be enforced — **but not at the gate alone.** One punch produces a dial at BOTH ends, measured — so no single node's gate ever sees the attempt, only its own half, and a per-peer ceiling counted at one gate counts half of something. (An earlier version of this verdict said exactly one end reports the result and built the conclusion on that; a later run had both report, and the claim was withdrawn. Whether a node learns its own attempt's outcome is not pinnable here; the outcome reaches the DCUtR behaviour rather than the gate either way.) The attempt lifecycle therefore belongs to a DCUtR adapter, with a token for the attempt reaching the gate to be admitted or refused as a unit. **What is NOT measured is candidate multiplicity**: each endpoint dialled once, because loopback offers one address, so "a per-peer rule would refuse its own attempt's siblings" is read from the crate rather than observed and is not part of this verdict. And `contracts/CONNECTIVITY.md` §5's "no second `PeerConnected`" is work rather than an inheritance: the Swarm reports two `ConnectionEstablished` events naming the same peer, one relayed and one direct, with nothing below the runtime deduplicating them. The relayed connection survives the upgrade, so the fallback §13 requires has something to keep. **Hole-punch FAILURE is not observed** — on loopback a punch succeeds — so the cooldown and the retry ceiling are phase B.

**PHASE B REMAINS REQUIRED, and is what the exit gate needs**: public VM and home/symmetric/carrier NAT, two independently operated relay and probe services, relay loss and capacity denial, network-interface change, hole-punch success rates, and measured resource cost against the default budgets. Nothing in the phase-A record speaks to any of it. Server-mode reachability evidence for ADR-0034's v1 release gate — the item SPIKE-003 could not supply — is likewise still outstanding. **The ENVIRONMENT for the NAT rows now exists** at `spikes/spike-004/phase-b/`: rootless-podman containers forming two NAT domains whose mapping class is configured with nftables and then MEASURED rather than assumed, in both the endpoint-independent and endpoint-dependent rows. **On its own it closes nothing above.** Before 2026-09-26 no node ran in it, so it answered part of one of the six items — the NAT classes in BOTH halves RFC 4787 defines, and not the public VM or a carrier's CGNAT that the same item also names — and success rates remain a claim about the NAT population in the wild while interface change remains one about real hardware. **BOTH HALVES OF RFC 4787 ARE MEASURED THERE**: the mapping class, and — since `filter.sh` — the filtering class, by aiming an inbound the peer never asked for at the mapped external port and recording which sources arrive. `conntrack` alone gives a port-restricted cone, and the harness can also build an address-restricted and a full cone, which exist so the classifier has a positive control for every branch rather than one reachable answer. **Neither NAT row licenses a claim about a hole punch SUCCEEDING even so**, and the reason is no longer filtering: it is that the third input is the implementation — DCUtR's address exchange and timing — and until 2026-09-26 no node ran there; a NAT row licenses a claim about what a punch would FACE, and the node rows' punch row (below) is what now speaks to succeeding. Whether a containerised matrix can satisfy the exit gate's NAT row — with the population claim, the public VM and a carrier's CGNAT explicitly deferred — was an owner decision that belongs in the plan, and **the owner ruled on 2026-09-09: it does, with those three deferrals recorded.** They are carried forward as named limits rather than discharged, the shape Stage 9 used for the mDNS mechanism and Stage 10 for ADR-0034's release gate. The ruling settles one of the six items above and leaves the other five as phase B, so the stage still cannot close on this evidence; the plan's Stage 11 section carries the ruling and what it does not settle.

**Phase B node rows — verdict (2026-09-26, architect-cto; closure the owner's).** The shipping substrate, pinned by revision, ran as nodes on that matrix (InterWeave #127, merged ef09e31a; the record is `spikes/spike-004/phase-b/README.md`'s node-rows section and `REPRODUCTION-2026-09-26.log`), one row per remaining item, each PASS against a control or MEASURED against a contract. **Two relay and probe services — PASS**, each relay verified by the other's probe, the client's probe refused by its NAT, a reservation on each relay carrying its verified address; with the limit stated: the two are two processes on one host under one operator, so RELAY.md §7's operational independence is carried as a named deferral beside the public VM, not discharged. **Relay loss — PASS**: r1 killed, the loss reported, standing one of two, a dialer reaching the client over r2 and failing through r1. **Capacity denial — PASS**: r1 at a ceiling of one refuses the second client `ResourceLimitExceeded` and both keep r2; the control at a ceiling of two refuses nobody. **Network-interface change — MEASURED, NOT MET**: the change is reported, but for 120 s after removal and 120 s after reconnection the client rebuilds nothing, still counts both relays, and a dialer through either fails to reach it — the contract's rebuild (`contracts/CONNECTIVITY.md`) did not happen; the rules that close it are decided (`transport/libp2p/CONNECTIVITY.md` §14: the runtime closes connections over a removed address; relay control connections carry a keepalive, the owner's "keepalive yes") and built by p2p-network-dev's code PR; the row is met when that PR lands and the row re-runs. **Hole-punch success rates — MEASURED against two built classes**: endpoint-independent mapping 10 of 10, endpoint-dependent 0 of 10 as RFC 4787 predicts; an earlier 2 of 10 is attributed to the harness, most likely its shared port across trials (the port-control log measures the port; why the port matters is an inference), not to the substrate; rates against the NAT population in the wild remain the deferral the 2026-09-09 ruling named. **Resource cost — MEASURED within the default budgets**: about 56 KB and one descriptor per reservation, 37 KB and no descriptor per circuit, about 4.7 MB at the 128-circuit ceiling — with the recorded fact that the ceiling is a table size and the crate's per-IP limiter a token bucket of 60 refilled one a minute, so with hour-long circuits the ceiling of 128 is reached by three source addresses at once or by two in about four minutes (RELAY.md §8). Four findings the rows produced are rules now: RELAY.md §8 reads the limiter as the bucket it is and offers hop only while the relay holds a verified address (the phantoms that held a ceiling), CONNECTIVITY.md §14 closes on removal and keeps relay control connections alive. **What this verdict does not do**: it does not close phase B — one row is NOT MET and four deferrals stand (the hole-punch rate against the NAT population in the wild, the public VM, a carrier's CGNAT, independently operated services); closure is the owner's decision, put to them with this text, and phase B closes only when the interface-change row is met or the owner defers it.

**Phase B — closing record (2026-09-26, architect-cto; the owner approves by landing this text).** The one row the verdict left NOT MET is met: the rules CONNECTIVITY.md §14 (5) and RELAY.md §8 decided were built on InterWeave #129 (p2p-network-dev), and the early and interface-change rows re-ran at that PR's final runtime code (pin 36fd72a2; the log commit 3e3edb4d, `REPRODUCTION-2026-09-26-rebuild.log` replacing the 680bbe10 run): at the removal both relay control connections closed, both relays saw theirs end within the window, both reservations were rebuilt within 55 s of the reconnection, and a dialer reached the client through a relay; early granted nothing before r1's verification at 35.0 s and denied no ask for room. The four deferrals the verdict named — hole-punch success rates against the NAT population in the wild, a public VM, a carrier's CGNAT, operationally independent relay and probe services — the owner deferred on 2026-09-26 (relayed by p2p-network-dev-01 in GZCoord `01a0df6c-60fd-7efb-9561-edd93bff9802`), carried forward as named limits exactly as the 2026-09-09 ruling carried the NAT row's three. With that, **phase B closes** (on this record's landing; the date above is the record's): every item PASS, MEASURED (cost within the default budgets), or MET, and every remaining limit named and deferred by the owner. The interface-change row was a container network disconnect, not a real interface on hardware — the same posture the verdict accepted for the NAT rows — and whether that becomes a fifth named limit is the owner's to say. What this record does not do: it does not close Stage 11 — that is the plan's decision, taken there against the stage's exit gate with these limits in view — and it does not touch the mDNS deadline (SPIKE-010's node rows), which is separate and open. This text lands after #129 (#130) and the owner's arming of it is the approval.

**Stage 11 closed on this evidence (2026-09-27, on the owner's word; the record is the plan's §14, Prerequisite section and exit gate `Met.` block), the four limits carried by name, the fifth (interface change on hardware) carried open for the owner; ADR-0034 §7's release gate is a separate decision and consumes them with the limits stated; the connectivity contracts stay `approved` until the composition root serves them (they flipped to `active` at Stage 12's close, 2026-09-28).**

**The public-VM row ran on 2026-12-05** (#842; `spikes/spike-004/public-vm/README.md`): a relay on a forwarded public TCP port, its address operator-declared under ADR-0035, served a reservation and a circuit to a client behind NAT. The plan's §14 reads it against the carried limit: narrowed, not discharged, with ADR-0035's rules 3, 4 and 5, UDP/QUIC, IPv6, hole punching across NATs, an AutoNAT positive control and a wrong declaration named as unmeasured, and the AutoNAT re-test follow-up open.

---

## SPIKE-005 — same-user IPC hardening (conditional)

**Objective:** determine whether the mandatory split data/admin socket boundary plus OS ownership/permissions are sufficient for target deployments or whether same-user client authentication/user-presence is required.

**Experiment:** hostile same-UID local client attempts against both sockets. Prove that data-socket `client.kind` spoofing cannot obtain `admin.*`, then evaluate the residual case where hostile same-UID code can directly open the admin socket. Compare stricter admin-socket ACL/service-account layouts and viable OS-native credential/user-presence mechanisms.

**Evidence:** threat-model fit, platform coverage, operational cost, and whether a stronger credential can be kept out of config/logs/network payloads.

**Decision unlocked:** retain split-socket OS-boundary trust for same-UID deployments or add a stronger local authentication/authorization mechanism without merging the sockets.

**Not run in Stage 18 (the owner's word, 2026-10-11; the plan's §21 decided (3)).** The spike stays conditional: `threat-model.md` lists fully malicious same-OS-user code among the non-goals, and ADR-0037's Security implications keep this spike as the explicit path should a deployment need same-user hardening — that deployment is the trigger. Stage 18's gate proves the boundary that is claimed (the data socket never grants `admin.*`; a foreign uid is refused before `hello`) and records this residual in its matrix.

## SPIKE-006 — identity-recovery portability

**Objective:** verify that the pinned rust-libp2p identity API can export/import the exact Ed25519 32-byte secret boundary assumed by `interweave-ed25519-bip39-entropy-v1` and reproduce the same PeerId across backup/restore.

**Experiment:** non-production local harness only. Starting from the test-only zero-secret fixture and multiple CSPRNG-generated Ed25519 identities, obtain the portable secret bytes using the supported identity API/serialization boundary, encode/decode the 24-word BIP-39 entropy form, reconstruct the key, and compare public keys and PeerIds. Exercise process restart and the exact dependency versions selected for implementation. Also prove that the BIP-39 PBKDF2 seed output is never accepted as the transport secret. Explicitly verify which rust-libp2p API exposes the exact 32-byte Ed25519 secret seed used by the recovery format; do **not** derive mnemonic entropy from an opaque/private-key protobuf blob or any 64-byte expanded `secret || public` representation. Exercise the read-only `identity verify` path separately from restore.

**Evidence:** byte-for-byte secret round trip, the repository golden fixture PeerId, random-key round trips, documented API calls/serialization assumptions (including the exact 32-byte seed accessor/import path and any larger protobuf representation encountered), verify-only no-write behavior, and confirmation that no mnemonic/private-key material enters logs, IPC, crash reports, or network traces.

**Decision unlocked:** production `transportctl identity backup/restore` implementation against the frozen recovery contract. If the current library boundary cannot reliably expose/reconstruct the exact Ed25519 seed, keep recovery implementation disabled and revise the identity serialization adapter without silently changing the mnemonic format.

**Result (2026-08-19): PASS**, against `libp2p-identity 0.2.14` — the version `libp2p 0.56` depends on, re-run when Stage 4 showed the originally-measured 0.3.0 would have put two incompatible `Keypair` types in one graph. Every answer was identical. Evidence and the reproducing harness are in [`spikes/spike-006/`](../../spikes/spike-006/README.md). The golden all-zero entropy reproduces the frozen public key and PeerId through libp2p, and 64 CSPRNG identities round-trip byte-for-byte.

**Re-checked 2026-09-19 at `libp2p-identity 0.3.0`, not re-run.** The `libp2p 0.57` bump moved the graph past the version this verdict was measured against. Its three findings were re-established by READING 0.3.0 — `SecretKey::to_bytes` still `pub(crate)`, `Keypair::to_bytes` still the 64-byte seed‖public, `try_from_bytes` still zeroing the caller's buffer — with the frozen fixture round-tripping and the suite green; the check is recorded beside the harness's pin. The result line above keeps its date and its version because that is what was measured: a re-run would overwrite the record rather than confirm it (the preamble's frozen-spike rule), and a finding that must keep holding belongs in the production suite.

Three findings constrain the adapter:

1. `ed25519::SecretKey::to_bytes()` is **`pub(crate)`**. The only public path to the raw seed is `AsRef<[u8]>`; an implementer reaching for the obvious accessor will not find it, and the tempting next move — `Keypair::to_bytes()` — returns a different, 64-byte thing.
2. That 64-byte form is `seed || public`, **not** `expanded || public`, so its first half is genuinely the seed. It is still not what the adapter should use: a 64-byte intermediate is one refactor away from being mnemonic-encoded whole, which this spike's objective forbids.
3. `try_from_bytes` **zeroes the caller's buffer** on success. An adapter passing its only copy loses it, and nothing at the call site says so.

## SPIKE-007 — encrypted software-key envelope

**Objective:** select and validate an audited passphrase-encrypted at-rest envelope for exportable Ed25519 software identities as an optional v2.x feature, without changing PeerId or the mnemonic recovery format.

**Experiment:** evaluate maintained Rust implementations/formats that provide a memory-hard password KDF plus authenticated encryption (for example an age/scrypt-style envelope or another reviewed equivalent). Exercise wrong passphrase, parameter/version migration, atomic rewrite, crash recovery, unattended-daemon constraints, memory/secret handling, and interaction with mnemonic backup/restore. Do not design a bespoke cipher/KDF format in this repository.

**Evidence:** pinned external format/library and parameters, interoperability fixture, failure/recovery behavior, explicit unlock UX/credential source — for an automated client's profile a source no person types that the daemon and the client read themselves, never the launching control agent's environment, arguments or IPC, and `filesystem-only` kept selectable per profile (ADR-0038 and ADR-0060 decision 3, A 2026-10-30) — and proof that passphrases/plaintext private keys never enter normal config/logs/IPC/network traffic.

**Decision unlocked:** add a versioned `identity.key_protection=passphrase-envelope` v2.x option. Until this spike/ADR follow-up lands, standard v1 remains `filesystem-only`.

## SPIKE-008 — Android execution / store-policy viability

**Objective:** validate the selected Android foreground-service lifecycle for persistent first-party P2P messaging.

**Experiment:** build a non-production harness on minimum/current target APIs; start the service from allowed user-visible paths; exercise backgrounding, process reclamation, force-stop/relaunch, notification behavior, Wi-Fi/cellular changes, Doze/OEM-like constraints where measurable, and current Google Play foreground-service declaration/review requirements for `remoteMessaging`. Validate the dedicated non-exported recovery Activity with `android:excludeFromRecents=true` and `FLAG_SECURE`, including screenshot/screen-record/task-snapshot behavior, and validate packaging backup rules on cloud-backup/device-transfer capable devices/emulators. Prove identity/config/human-store exclusions remain effective on the supported Android backup-rule variants and that a partial system/device-transfer restore cannot manufacture or silently replace a transport identity. Also exercise ADR-0044 restart retention: pending outbound + unread/kept inbound survive local process restart, while terminal/read-unkept content does not.

**Evidence:** lifecycle trace, target-SDK/service-type policy matrix, restart/offline behavior, battery/network observations, screenshot/recents behavior, manifest/data-extraction/full-backup rule inspection plus restore matrix for security-sensitive/human-store state; verify future explicit message-backup eligibility would include only unread/kept inbound and exclude pending outbound.

**Decision unlocked:** production Android stay-reachable packaging. Failure does not authorize hidden FCM/cloud dependency; it requires an Android lifecycle ADR update or foreground-only availability claim.

**Result (2026-10-09): PASS, within the bounds below** — six recorded parts on one device (Samsung SM-A405FN, Android 11 / API 30, TEE keystore, Samsung power manager), the runs in [`spikes/spike-008/`](../../spikes/spike-008/) (`REPRODUCTION-2026-10-06.log`, `-07.log`, `-07b.log`, `-07c.log`, `-07d.log`; the committed harness pinned to the production store at d019ac06 — part 6 ran RE-PINNED LOCALLY to 03434804, the store change, as the -07d log's header records; the pin moved to 03434804 under the frozen-spike rule on InterWeave #242, merged 051f65bc, the README recording it beside part 6). What the evidence establishes, by the README's ids:

1. **The foreground service is the stay-reachable host.** It starts from a person's path (the launcher) with the `remoteMessaging` type (L1, P1 — granted, not enforced, on API 30); an ongoing, no-clear notification that names nothing, which a person cannot swipe away (L1, L9); after a SIGKILL the service is back in about 1.4 s as a sticky restart (L4); it lived an hour in the foreground on charge with every heartbeat on time (L2); through forced deep Doze it kept its process and the network — a TCP handshake every heartbeat, 13–28 ms (L3, parts 3–4).
2. **Three ways it stays down, and only a person brings it back:** `am force-stop` (L5), a reboot — no boot receiver, nothing starts by itself (L8), and Samsung's *Deep sleeping apps*, which kills the service outright with `RUN_ANY_IN_BACKGROUND = ignore` (L6). The availability claim of `human-client-android.md` ("continuous reachability from a user-visible interaction … does not claim it can resurrect") is the one the device bears out; standard v1 adds no boot receiver (ADR-0042's user-presence key could not unwrap at boot in any case, SPIKE-009 D4/D5).
3. **A Wi-Fi reconnect is a NEW network** (L7: `net-lost` 601, then 602 unvalidated, validated 0.6 s later): §20 step 5's binding MUST treat every network change, a reconnect included, as a re-bind — the runtime requirement this spike fixes, written into step 5.
4. **Backup and transfer:** standard v1 (`allowBackup=false`) refuses `bmgr backupnow` outright (B1); with the exclusion rules alone a backup, uninstall and reinstall restored the included control and nothing else — the wrapped identity, config, recovery scratch and human store were absent and the store reopened empty (B3). Nothing sensitive comes back; that a reinstall then enters recovery-required and never manufactures a PeerId is the production client's test (§20 step 7).
5. **The store on the device:** the census survives kill, force-stop and reboot with nothing released coming back (S1); `backup_eligible_content` never lists a pending row (E1); duplicate suppression survives a restart (parts 3–4); a full store hits SQLite's real `DiskFull`, reads `Degraded`, refuses the next commit and keeps every committed message readable (conformance 14); `HumanStore::open` creates its directory at `0700` and refuses one made `0771` — the directory's own owner-only rule; the measured path, `files/human/`, predates ADR-0028's trust-boundary amendment (2026-10-08), under which a private directory sits directly under the app data dir and one under the platform's `0771` `files/` is refused — §20 gate (d)'s platform test, not this run; and, after the part-6 store change this spike forced (`secure_delete`, WAL truncation at release, open and close; `RETENTION.md` §8), **no released content remains in any file of the store**, open or closed, in either release order, at 14–22 ms median per release.
6. **The recovery screen:** `screencap` refused (an empty file), `screenrecord` black, recents blank while current (R1–R3; R2 on One UI / API 30 only).

**Not established, carried into §20's batches as named tests or recorded limits:** natural Doze and a real low-memory kill (forced Doze and a self-SIGKILL stood in); the current target API's enforcement (`remoteMessaging`, `dataExtractionRules`, a dismissible ongoing notification on API 34+) — needs an API 34+ device, the first instrumented run of step 3 records the API level; other OEMs' power managers and plain *Sleeping apps*; cellular transitions (no mobile data on the device); battery and network accounting (`batterystats`, `netstats`) never recorded; the Play policy text never quoted with its date; B2 **not run by the owner's decision of 2026-10-07 (no backup on Google, by design)**; B4 device-to-device and B5 Smart Switch (a second device); duplicate suppression and the byte search across a reboot; a power loss mid-truncate; L2 with the screen off or unplugged; R2 on other launchers and API levels; freed pages after `VACUUM` or reuse, the one-time rewrite's cost on a large store, and media remanence below the database; API 33+'s `POST_NOTIFICATIONS` grant (never requested by the harness); Play review itself. One requirement, not a limit: the harness opens Recovery through an exported entry point, which a production client MUST NOT (step 7). None of these inverts a conclusion above; each is a bound on the claim, written here so the closing record of Stage 17 names which it closed and which it carried. **Measured since (2026-10-20, Stage 17 gate (b)'s device run, on record with #358):** the current target API's `remoteMessaging` enforcement — on a Pixel 9a at API 37, an app declaring targetSdk 36 ran `.NetworkService` in the foreground with type `0x200`, kept it foreground in the background and restarted it as a foreground service after process death (`apps/human-android/device-runs/2026-10-20-gate-b.md`; `apps/human-android/STORE-CHECK.md` cites it for the target-SDK half); that item leaves the carried list, the rest stays as written. **Measured since (2026-10-31, the Pixel 9a's device run, `apps/human-android/device-runs/2026-10-31-pixel-9a.md`):** notification arrival at API 37 under the `POST_NOTIFICATIONS` grant — given by the person, which the instrumented case requires at API 33 and later and does not make — `app_lifecycle`'s arrival case passed 3 runs of 3, the notice posted on the `messages` channel with the text absent from `dumpsys`; the grant item leaves the carried list, with the record's own bounds (adb's reversed port carried the sender, the notice was read from `dumpsys` and not seen, the process-death case was not run). The same run put the Wi-Fi drop of finding 3's re-bind rule in the app's own log for the first time: the networks it was told went to none and then to the LTE address within two seconds of the switch, one process throughout; the loss callback still writes no line of its own, so the instrumented network-callback case stays carried to the owner's release gate as §20's closing record says.

**Decision taken:** production stay-reachable packaging proceeds (§20 steps 2–4, 9–10) on the foreground-service model as measured, with the availability claim bounded as in 2 and the network re-bind rule of 3; no FCM or cloud dependency is authorised. ADR-0041's condition — `remoteMessaging` "subject to SPIKE-008 target-SDK/Play-policy validation" — is NOT met by this run (API 30 accepts the declaration without enforcing it; the Play text was not quoted) and stays open, carried to step 3's first instrumented run on an API 34+ device and step 10's store-listing check; the lifecycle model itself needs no ADR update. (2026-10-19: the Play half of that condition was withdrawn by ADR-0056, superseded the same day by ADR-0057 — no store, no Google Play services — leaving the target-SDK half with step 3. 2026-10-20: that half was measured by Stage 17 gate (b)'s device run on the Pixel 9a at API 37, as the "Measured since" sentence above records, so the condition is met and nothing of it stays open; the carry to step 3 and to a store-listing check is discharged.)

## SPIKE-009 — Android exact-key custody

**Objective:** validate Android Keystore wrapping without changing the Ed25519/PeerId/recovery contract.

**Experiment:** generate AES-256-GCM AndroidKeyStore wrapper; wrap/unwrap the fixed 32-byte recovery fixture; verify identical rust-libp2p PeerId; test TEE/StrongBox reporting, user-presence and background-compatible modes, lock/reboot/process restart, key invalidation and ciphertext tamper. Exercise the in-app 24-word picker, confirm there is no clipboard path or normal free-text mnemonic field, inspect IME/autofill/analytics/crash/state surfaces for phrase leakage, and validate `stay-reachable + user-presence` emits `background_restart_requires_user_authentication=true` after restart until local authentication succeeds.

**Evidence:** exact seed/PeerId round trip and failure matrix; phrase-UI exfiltration checklist; no mnemonic/seed in clipboard, normal IME path, logs, analytics, saved state or crash artifacts; availability diagnostic/restart trace.

**Decision unlocked:** Android production key-at-rest implementation.

**Result (2026-10-09): PASS for what a spike can measure; the client-side clauses of §20's gate (a) are step 7's tests** — the host half (2026-10-06, [`spikes/spike-009/harness`](../../spikes/spike-009/harness), against the production identity derivation pinned by revision) and the device half (2026-10-06, D1–D7 in four recorded parts, [`spikes/spike-009/device`](../../spikes/spike-009/device), the same Samsung SM-A405FN). What the evidence establishes:

1. **The exact seed round-trips and the PeerId is preserved.** The fixture seed derives the frozen PeerId with no KDF in between (H1); AndroidKeyStore AES-256-GCM wraps and unwraps the exact 32 bytes in both key modes, each wrap under a fresh IV, the seed re-deriving the frozen PeerId on the device (H2, D2); both keys are generated inside secure hardware, the user-presence key's authentication enforced there (D1). StrongBox is **absent on this device, recorded, not tested** (D1).
2. **A tampered or foreign envelope never yields a seed.** All 528 single-bit flips of the 66-byte envelope are refused, host and device with the same tally (481 authentication, 32 magic, 8 version, 7 policy) (H3, D3); truncated, extended and empty envelopes are refused (H4); another wrapping key — what an invalidated-and-remade Keystore key looks like — fails authentication (H5); a swapped-but-valid policy byte and an envelope opened for another profile's PeerId both fail (H6, H7, D3).
3. **Invalidation refuses the wrapped secret, with two signals, and gives no seed back.** A credential change to Swipe invalidates the user-presence keys — `UnrecoverableKeyException` from `KeyStore.getKey` — while the background keys still unwrap, the control (D6a); a biometric enrollment invalidates the per-operation key — `KeyPermanentlyInvalidatedException` from `Cipher.init` — while the timed key survives (D6b, part 4). Recovery is entered on either signal. **What D6b did not isolate:** part 3's event also re-enrolled a fingerprint and may have passed the credential flow, and part 4's keys were not each unwrapped before the event, and the per-operation key was never used before the event (its pre-event `Cipher.init` was seen by the operator, not recorded; the prompt went unanswered) — so the timed key's survival AND the per-operation key's invalidation are each read from Android's documentation and part 4 together, not from one clean before/after on one key; the README's re-run (each fresh key wrapped and unwrapped once before the event) is carried.
4. **The two key modes behave as ADR-0042 describes.** The background key unwraps after `force-stop`, under the keyguard and after a reboot (D4); the user-presence key wraps and unwraps only inside its 60 s window after a device-credential unlock, across a process kill, and is refused `UserNotAuthenticatedException` outside it (D5) — so a stay-reachable service cannot resume on its own after a restart under user-presence, as `android-key-custody.md` says.
5. **The envelope layout is adopted as the Android identity envelope format:** `IWK1 (4) | version 0x01 (1) | policy (1) | iv (12) | ciphertext (32) | tag (16)`, 66 bytes, associated data `magic | version | policy | PeerId (UTF-8)`, the PeerId kept beside the envelope and re-derived on unwrap — the Keystore produces exactly these bytes (D2), and the header is authenticated, never trusted (H6). The contract text (`android-key-custody.md`, an ADR-0042 amendment) lands with §20 step 6's batch; until then this paragraph is the decision.

**Not established, carried as step 7–8 requirements and tests:** the in-app per-position BIP-39 picker — D7 was measured on a free-text stand-in that ADR-0042 forbids, with words injected by adb, so the picker, `FLAG_SECURE` around it, the IME-free path and the clipboard refusal are step 8's instrumented tests with a positive control for the log and storage searches; the `background_restart_requires_user_authentication` diagnostic (D5's restart diagnostic was not produced) is step 7's; StrongBox reporting and API 34+ behaviour need another device; whether Samsung Keyboard honours the input flags, the IME window outside `FLAG_SECURE`, and system_server's saved-state and crash artifacts were not observable from adb; the D6b re-run above. ADR-0042's "SPIKE-009 validates … recovery-screen exfiltration controls … and the restart diagnostic" and `android-key-custody.md`'s "SPIKE-009 must verify …" describe what is carried here, not what was measured: both gain a carried-to-steps-7–8 note with step 6's batch, beside the envelope's contract text. **The gate's client-side clauses** — the app enters recovery on invalidation, never mints a new key over the profile, and restores the PeerId from the recovery phrase — are what the production client shows in step 7's tests, over the derivation this spike proved (H1, D2); the spike shows the refusal and that no seed comes back.

**Decision taken:** Android production key-at-rest implementation proceeds (§20 steps 6–8) on Keystore AES-GCM wrapping in the two modes as measured, the IWK1 v1 envelope as the format, both invalidation signals routing to recovery, and the picker and the restart diagnostic as the step 7–8 acceptance tests.

---

## SPIKE-010 — LAN multicast domain and mDNS discovery

**Regime: release gate** (the preamble's second regime). The claim is
about the shipping `mdns` mechanism on the shipping substrate, so the
harness's pin moves only in the change that re-runs the rows and
re-records the verdict — SPIKE-004 phase B's rule, for the same reason.
Home: `spikes/spike-010/`, built by p2p-network-dev; this entry and its
verdict are the roadmap's. Opened 2026-09-20 on p2p-network-dev's
request: `DISCOVERY-CONFORMANCE.md`'s multicast tests need two peers on
a multicast domain, and the development host offers none it controls —
`lo` carries no `MULTICAST` flag, and the shared interface's multicast
behaviour would be INHERITED rather than chosen, which is what phase B
exists to avoid for NAT. A test that passes because a network nobody
measured happened to carry the packet is not evidence, and the harness
is not built on one.

**Objective:** give the deferred multicast tests a multicast domain
whose behaviour is chosen and then MEASURED, with the negative case as
a control, and run them there against the built mechanism — the run
that turns the Stage 11 `mdns` deadline from TAKEN-NOT-MET to MET (the
plan's §14).

**Experiment:** phase B's shape, for multicast. Rootless podman forms
two domains: one whose bridge carries link-local multicast
(`224.0.0.251:5353`, `ff02::fb`), one that blocks it. The environment
rows come first and no node runs in them: a probe that is not libp2p
sends on each domain and an observer in a second container records what
arrives — arrival on the carrying domain, none on the blocking one — with
the kernel, podman and network-backend versions printed into the
transcript, since those are what would age the rows. The node rows
follow once the mechanism exists: two nodes on the carrying domain, two
on the blocking domain, and one whose interface set changes under it.

**Expected evidence:**

- the carrying domain carries and the blocking domain blocks, measured by the probe before any node runs — the environment proves itself, as phase B's NAT does;
- **the flood row (added 2026-09-25, ADR-0053 rule 9):** the released crate's record store under a flood of distinct unsolicited announcements, in a second chosen domain — an unprivileged user network namespace with a dummy multicast interface, needed because the crate skips loopback and the host's shared interface does not loop multicast back (measured). MEASURED 2026-09-25 against `libp2p-mdns` 0.49.0 as released (`spikes/spike-010/harness/REPRODUCTION-2026-09-25.log`, pinned by the harness's own lock): 65,536 of 65,536 held, about 3 µs → about 213 µs inside `poll` per new record, about +14.5 MB resident — the adversarial coverage `DISCOVERY-CONFORMANCE.md`'s Decision 2026-09-25 owed. Re-run against the vendored crate once ADR-0053's caps land, expecting the store to stop at the provider's shape — 256 peers, 8 addresses each — rather than any count, the time per record to stop rising, and the excess to appear in the drop counters; the permanent assertions live in `crates/transport/libp2p/tests/` in the same namespace and fail where it is unavailable;
- two nodes on the carrying domain discover each other, and every candidate reaches `DiscoveryManager` through the provider's normalization, bounds and dedup, attributed to `mdns` (guarantee 12);
- on that same exchange the Swarm's address book is unchanged: the wrapper swallowed the transport behaviour's address emission and answered its pending-dial hook with nothing — both doors, f85dd27 — and the only dialable address is the one admission produced (guarantee 13, ADR-0011);
- on the blocking domain the provider reports degraded, the static provider and the transport are unaffected, and nothing panics or exits — `providers/mdns.md` §Failure, measured for the first time rather than driven through `report_backend_down`. **Not producible by the mechanism as built (2026-09-25):** only a failed interface watcher raises `MdnsUnavailable`; the crate logs a failed multicast bind, join, send or receive internally and emits nothing (mDNS review F4, de65089), so a blocking domain is silent, and silence is also what an empty LAN sounds like. The detector `providers/mdns.md` §Failure decides is owed before this row can run. **Produced 2026-09-27** (the row's two shapes, `spikes/spike-010/REPRODUCTION-2026-09-27.log`): a HOST that drops its outgoing multicast fails the send with EPERM, the vendored crate reports `InterfaceFailed`, the runtime surfaces `MdnsInterfaceFailed`, the mDNS provider reads Degraded while the static provider stays Healthy and a dial succeeds; a PATH-blocked domain — every member drops arriving multicast in its own namespace, the path emulated at each receiver; no bridge or switch was measured dropping — discovers nothing and is correctly NOT degraded, silence not being the signal, as this document said. The row as written expected degraded on that blocking domain; the run split it into the two shapes, and only the host-blocked one degrades — the path-blocked one is the control that shows the detector does not infer failure from silence;
- a crafted announcement carrying an address the learn-site boundary refuses (ADR-0052) is dropped there, with the reason recorded, and a lawful one is not;
- expiry rows are not repeated here: Stage 9's tests bind them and are met.

**Decision unlocked:** the multicast conformance tests bind as met and
the Stage 11 `mdns` deadline reads MET in the plan's §14. The
assertions above are promoted into `tests/discovery-conformance` as
permanent tests that run wherever this harness's domain exists. Where it
does not, a promoted test's outcome is "not run: no multicast domain",
said in the run's output — never a pass, never a failure filtered out —
and in the CI job that builds the domain, the domain's absence is a
failure. Not this spike, carried as named limits if the verdict needs
them: a LAN population in the wild, interface change on real hardware,
and IPv6-only domains beyond the one row above.

**Verdict (2026-09-27): PASS on every row; the Stage 11 `mdns` deadline
reads MET.** Read off `spikes/spike-010/REPRODUCTION-2026-09-27.log` (a1b37dd2 on #131), six
rows in one pass against the built mechanism at af489d38 — the
workspace's pin with the vendored `libp2p-mdns` patched in from the same
revision, the node built `--locked`, its sha256 printed per row: env
(the carrying bridge carries `224.0.0.251:5353`, the path-blocked one
does not, a unicast control proving the observer listened); discover
(candidates attributed to `mdns` through provider and manager,
guarantee 12; guarantee 13's both doors by the root funnel — 0 → 0
around a dial to the discovered peer, 0 → 2 around a dial while
connected as its control; the mutation that opened each door in turn
and failed the row is `spikes/spike-010/README.md`'s, run by hand
before the recorded run and not in the log); path (no discovery, not
degraded — members dropping arriving multicast, not a measured path
element); host (EPERM →
`MdnsInterfaceFailed` → Degraded, static Healthy, dial ok); crafted (a
circuit announcement refused at the learn site as relayed, ADR-0052, a
lawful one admitted; that a loopback literal cannot be crafted — the
crate rewrites the first host to the packet's source — is the README's
source reading, not a row); ifchange
(rediscovery after the interface returns at a new address, no mDNS
failure since). The flood row stands from 2026-09-25; its re-run against
the vendored crate is superseded, under ADR-0053 rule 9, by the
permanent `crates/transport/libp2p/tests/mdns_bounds.rs`, which asserts
the shape cap and the drop counters — and not the per-record time,
which the row expected to stop rising and nothing asserts: a named
limit below, not a pass. ADR-0053
rule 9's three conditions of MET hold: rules 2–5 and 10 are on `main`
with those tests green in CI, and `DISCOVERY-CONFORMANCE.md`'s
multicast tests have run against the built mechanism. **Named limits,
not met by this spike:** IPv6 (`ff02::fb` was named above and no row
ran on it), a real LAN population, real hardware's interface change, a
real path element dropping multicast (emulated at the receivers), and
the flood row's per-record time under the caps (not asserted).
**Owed after the verdict, p2p-network-dev's:** the promotion above —
every row above, env to crafted, as permanent tests in
`tests/discovery-conformance` (ifchange stays the harness's: its
subject is real hardware's territory) that report "not run: no multicast
domain" where the harness's domain is absent, and the CI job that
builds the domain. The verdict does not wait on the promotion: MET is
read off the recorded run, which is what this entry said it would be.

## SPIKE-011 — the encrypted human store

**Regime: release gate** (the preamble's second regime), as SPIKE-010:
the claim is about the shipping store on the shipping targets, so the
harness's pin moves only in the change that re-runs the rows and
re-records the verdict. Home: `spikes/spike-011/`, built by rust-ui-dev;
this entry and its verdict are the roadmap's. Opened 2026-10-21 by
ADR-0060, which decides the property (the whole store file, its
write-ahead log and journal ciphertext at rest under a per-profile key
the platform seals) and leaves the mechanism to this spike within its
decision 4.

**Objective:** select and validate an authenticated page-level cipher
for the human store that builds for every target the clients ship on,
`aarch64-linux-android` included, and costs within ADR-0060 decision
4's criterion against a plaintext baseline this spike defines first:
no store benchmark and no store-health time budget exist in the tree.

**Experiment:** build the first candidate — the page-cipher
amalgamation `rusqlite` already offers — for Linux and Android, with
and without a vendored TLS library for its primitives; define the
baseline — open, commit-unread and read-conversation timings — the last being what was then the client's start-up walk over the store (`listing.rs` `list_all`, the read the client made, A 2026-10-21; removed by #520 on 2026-10-31 once every client started windowed, A 2026-10-31 below) — on the
plaintext store, on the desktop host and on the Stage 17 reference
device — and measure the same on the encrypted one, against the
criterion (within twice the baseline per operation, a cold open under
one second on the device); measure RETENTION.md's
deletion property (released content absent from every file of the
store after a clean close and after the next open following an unclean
one) on the encrypted file; exercise a wrong key, a missing key file,
a version bump of the key file format, the plaintext-to-encrypted
rewrite under a crash at each step, and a rollback build opening the
encrypted file; record the licence of every crate the build adds and
whether `check_vendored_advisories.sh` sees it.

**Evidence:** the pinned crate features and versions; the figures per
target; the deletion measurement; the licence list and the advisory
coverage; the failure behaviours; and, if the first candidate fails a
bound, the same figures for the column-AEAD fallback with what stays in
clear named.

**Decision unlocked:** plan §29 step 3. Until the Result pins a
mechanism, the store stays as it is and no §22 release ships a human
store.

**Result (2026-10-21): PASS for the first candidate, within ADR-0060
decision 4 on both targets; the column-AEAD fallback is not needed.**
The mechanism is SQLCipher 4.14.0 community, as `rusqlite =0.40.2`'s
`bundled-sqlcipher-vendored-openssl` builds it (`libsqlite3-sys`
0.38.2, OpenSSL 3.6.3 from `openssl-src` 300.6.1+3.6.3 through
`openssl-sys` 0.9.117, linked statically): the only build of the
candidate that links for `aarch64-linux-android`, whose NDK carries no
OpenSSL. The record and the reproducing scripts are in
[`spikes/spike-011/`](../../spikes/spike-011/README.md): the desktop rows
(`REPRODUCTION-2026-10-21.log`, `run.sh`), the rewrite and key-file rows
(`-rewrite-`, `rewrite.sh`), the index rows (`-index-`, `index.sh`) and
the device rows (`-device-`, `device.sh`); the harness takes the shipping
store by revision (the pin 1a4fa590, schema v7; schema v8 at c4a5af95,
below). What the evidence establishes:

- **The baseline, defined here**, on the shipping store opened by its own
  code: `open-cold` (a fresh process, the files' pages evicted first),
  `commit-unread` (one 512-byte unread commit, `synchronous=FULL`) and
  `read-walk` (every pending, unread and kept row through the store's
  three page reads, the walk `list_all` then made at a client's start),
  at 500 kept (the realistic store) and 2000 (a large one; the owner,
  2026-10-21), with a labelled stress row at 20 000.
- **The criterion is judged on medians**: each figure below is the median
  of three rounds' medians (30 repetitions a round), the cipher's against
  the plaintext's on the same side; the per-round extremes are given
  beside them.
- **The baseline's read, restated on the window (A 2026-10-31).** The
  start no longer walks the unread and kept rows: the start window
  (`design/2026-10-27-start-window.md`, plan §29's P2-1 entry) reads
  each conversation's newest row (`conversation_page`, by the
  per-conversation indexes), its count and the hidden counts over schema
  v10's and v11's kind indexes (`unread_counts`, `inbound_counts`,
  `shown_conversations`), the contact directory without photos, and the
  pending rows — those still whole, twice (`list_pending`, then
  `own_cards_pending`), and every inbound row once more whenever the
  kind version is stale (`reclassify_if_stale`) — the desktop since
  #515, Android since #517 and the command line since #519; #520 removed
  `list_all`. A conversation is read a page at a time under the model's
  held-row ceiling (`conversation_window`; `HELD_ROW_CAP` 1024), by the
  v10 per-conversation indexes and not by the walk's `(received_at,
  row_id)` ones, so the row above bounds a page only loosely and the
  page's own cost is not this harness's figure: it was measured on
  2026-11-04 by the client's own test (A 2026-11-04 below). The row keeps
  its meaning: one pass over every row of the store through the three
  page reads, which still exist and which the harness still calls. It
  is the rows' read and was never the whole start: at the pin the three
  walks were all of `list_all` (read at 1a4fa590), but from #359
  (95674b26, 2026-10-22, the cards across a restart) until #520 removed it,
  `list_all` also built the card proposals and the contact views, which
  no figure here timed; the window's contact directory read is outside
  them likewise. A
  command-line verb that prints a whole conversation (`messages`,
  `read`) walks it in two passes through the model's own commands — up to
  the top printing nothing and marking nothing read, then down through
  the gaps the ceiling left — so a row the ceiling let go is read twice
  and a held row once, a price taken for one read path (architect-cto's
  REPLY 01a18d00); its cost on a backlog of tens of thousands of rows was
  not measured (#519 names it unverified). What was measured, in release
  on an on-disk store with 512-byte rows, medians of 30, from a scratch
  harness and not this spike's: a full walk over the unread rows 5.8 ms
  at 2000 and 57 ms at 20 000, against this baseline's 5.3 ms at 2000,
  and the read of the unread cards alone by their kind 0.08 ms and
  0.11 ms (#521, c7c8d0fc, which took `proposals_again` off the walk).
  The spike record's sentence that the store had no per-conversation
  read describes the store at the pin, not today's.
- **The window's cost on a backlog (A 2026-11-04).** Plan §29's item
  left open at its close — the walk's cost on a backlog of tens of
  thousands of rows, not measured on the window's read — was measured
  by `crates/human/app-core/tests/window_cost.rs` (#556, rust-ui-dev-01),
  outside this spike's harness: a counting allocator in the test binary
  gives Rust's heap, `sqlite3_memory_highwater` SQLite's own, which
  allocates with libc past the counter, each step's peak above where it
  began, on an on-disk plaintext store holding one conversation of
  512-byte unread rows. At 20 000 rows (the desktop host above,
  release, one run; the `#[ignore]` case, run by hand): the windowed
  start 31.9 ms and 0.02 MiB of Rust heap beside 3.53 MiB of SQLite's;
  the conversation's first page 2.4 ms and 0.23 + 0.02 MiB; the walk to
  where the model asks no more pages 34.8 ms and 3.14 + 0.02 MiB over
  16 pages, ending at 1024 held rows with the oldest not reached —
  `HELD_ROW_CAP` and not the backlog bounds what an unread conversation
  pages in. The start's SQLite peak is the one figure that grows with
  the backlog — 0.10, 0.42 and 3.53 MiB at 200, 2000 and 20 000 rows,
  the first two in debug — its counts reading every index page into
  the page cache, which SQLite's default `cache_size` bounds; past
  20 000 not measured. The case in CI holds the start's and the first
  page's Rust peak, and the first page's SQLite peak, at 2000 rows
  within one page's measured slack of 200's, and fails under the
  mutation that makes the start read a conversation whole; the start's
  SQLite peak and the walk's figures it prints and does not bound. Not
  proved there: the phone's figures, the cipher store's (the rows above
  give the cipher's cost against the plaintext's), OpenSSL's heap,
  which neither counter sees, the view's drawing, and the command
  line's second pass down the gaps the ceiling left.
- **Desktop** (Core Ultra 7 155H, ext4): at 500 and 2000 kept every
  operation within x1.21 of the plaintext, at v7 and at v8, across the
  desktop and index runs; no single round above x1.93; a cold open of
  5-8 ms.
- **The Stage 17 reference device** (Pixel 9a, Android 17, API 37,
  f2fs), the store opened as the Android client opens it
  (`open_profile` under the platform's boundary): at 500 and 2000 kept
  every operation within x1.58 of the plaintext at v7 and v8, the largest
  the v8 walk at 2000 (7.7 ms against 4.9 ms). Per round, two of 36 pairs
  were above x2, both at v7: the walk at 2000, round 1 (19.7 ms against
  9.0 ms, x2.18), and the commit at 500, round 2 (1.69 ms against
  0.83 ms, x2.03); at v8 no round was above x1.85. A cold open of 42-54 ms
  against the one-second bound. That the cold open read from the medium
  rests on `posix_fadvise(DONTNEED)` and was not measured on f2fs.
- **The walk was quadratic**, each page a scan and a sort of the table:
  23.8 s on the desktop and 10.8 s on the device at the 20 000 stress
  row under SQLCipher. Schema v8 indexes `(received_at, row_id)` on both
  inbound tables (architect-cto's ruling, its own commit c4a5af95, the
  shape guard holding every index by name and column): 146 ms and 127 ms,
  and the walk at 2000 kept from 13.2 to 5.3 ms on the desktop.
- **RETENTION.md's deletion property holds on the encrypted file**, on
  the desktop and on the device: after a clean close, and after the next
  open following an abort, the pages as the engine decrypts them
  (`sqlite_dbpage`, a separate inspector build reading a copy) hold the
  kept marker and not the released one; the control, nothing released,
  finds both; a raw search of the files finds neither.
- **The failures**: a wrong key, the plaintext build on the encrypted
  file and the cipher build on a plaintext file each end the open as
  `NotADatabase`. A rollback never meets that error:
  the profile-format marker (ADR-0028's `profile-format.json`) is raised
  as the first act of the rewrite's step (a), and a build since the
  marker refuses the profile by it, naming both numbers (ADR-0060
  A 2026-10-21); a build from before the marker reads the encrypted file
  as corruption, ADR-0028's stated limit. The desktop key file (`IWSK`,
  a version byte, 32 bytes) missing, of a newer version or truncated is
  refused by name with the store's file byte-identical after.
- **The plaintext-to-encrypted rewrite** (decisions 3 and 6, prototyped
  in `harness/src/migrate.rs`) survives a crash after each of its seven
  steps: every next start ends with every row, one file, nothing in
  clear. The production rewrite must carry two things the engine does
  not: `sqlcipher_export` leaves `user_version` (the store's schema
  version) behind, and `ATTACH` creates the copy with the umask (0644),
  so the copy is created empty at 0600 first.
- **Two SQLite versions**: SQLCipher 4.14.0 is built on SQLite 3.51.3,
  the plaintext store on 3.53.2. Accepted within decision 4
  (architect-cto, REPLY 01a15f1a): from plan §29 step 3 the store's
  SQLite follows SQLCipher's releases, and an advisory on bundled SQLite
  that SQLCipher's cadence lags is the revisit trigger. The release notes
  between them were read: 3.52.0 was withdrawn; the WAL-reset corruption
  fix is in both 3.51.3 and 3.53.0; 3.53's self-healing expression
  indexes repair an index whose expression computed differently under
  another version or platform (the case seen in the field was floating
  point), and the store's only expression keys are `IFNULL(text, '')`
  over text.
  Nothing the store relies on is missing from 3.51.3.
- **What the build adds, and who sees it**: `openssl-src` (MIT OR
  Apache-2.0; the OpenSSL 3 it builds is Apache-2.0) and `openssl-sys`
  (MIT), both on `deny.toml`'s allow-list and neither in the root graph
  today; SQLCipher's C source inside `libsqlite3-sys`, whose licence field
  says MIT while the bundled SQLCipher is Zetetic's BSD-3-Clause, which
  `cargo-deny` does not see. All are crates.io releases, so
  `check_vendored_advisories.sh`, which judges `third_party/`, sees none
  of them; their RustSec coverage is the root graph's `cargo deny` once
  the store depends on them, and Dependabot's.

**Not established, carried to plan §29 step 3**: Android's Keystore
sealing of the key (decision 3: the harness takes its key from the
environment); the rewrite and the key file on the device; the
system-libcrypto build, which the phone cannot link and the desktop
measured within the same bounds and which this Result does not pin.
The Keystore sealing was read on a device on 2026-11-04
(`apps/human-android/device-runs/2026-11-04-samsung-a40.md`, #560): the
store key under its own alias, inside secure hardware, on the Samsung
A40, and its key file read by digest across a lock change and the cold
starts between, which shows the file persists and not its refusals; the
key file's refusals on a device, the rewrite there and the
system-libcrypto build stay carried.

## SPIKE-012 — withdrawn before it opened

Opened 2026-10-21 by the first draft of ADR-0061 (one embedded runtime per
identity in the one Android service, to measure two runtimes side by
side) and withdrawn the same day when the owner's clarification made a
user identity an EndpointId of the node (ADR-0061 as accepted): one
runtime, one lease per identity, nothing to measure. The number is kept
so that no later spike reuses it; the measurement it described is the
revisit condition of ADR-0061 for identities on the phone that no
counterparty can link.
