# ADR-0028 — amendment history

### Amendment 2026-09-28 — The profile lock lives in the state directory and is released, never unlinked; stale sockets go only under the lock; admin endpoint mutations are a runtime overlay

**Trigger.** Stage 13 (plan §16 (5)–(6)) builds the daemon and the
offline identity commands. The Decision said "runtime socket/lock" while
`configuration.md` filed lock metadata under mutable state, and nothing
said how a lock is taken, where a stale socket may be removed, or whether
an administrative endpoint change is configuration.

**What changed.** The lock lives in the state directory — reachable
offline, which the identity commands need — and is an exclusive
advisory whole-file lock (`std::fs::File::try_lock`) held for the
daemon's lifetime and by `transportctl identity backup`/`restore`, so a
running daemon makes restore fail at once; it is released and never
unlinked, because unlinking a flock file lets two processes lock
different inodes. Stale sockets are removed only by the lock holder and
only when the path is a socket owned by the daemon's uid; anything else
is fatal (failure-model.md's IPC bind security failure). Endpoint
enable/disable/default over `admin.endpoints.*` is a runtime overlay:
never written to `config.yaml`, lost on restart, reported as
`persisted: false`.

**Not changed.** The directory classes, the no-secrets rule, the
never-auto-regenerate rule for the key.

### Amendment 2026-10-07 — Admin trust changes are a persisted overlay in the state directory

**Trigger.** rust-ui-dev measured on the Stage 16 human client that a
peer revoked with `admin.trust.set` was trusted again after the daemon
restarted: trust administration (ADR-0037, A 2026-10-03) had been built
on the endpoint overlay's rule — runtime only, `persisted: false` — and
LOCAL-IPC.md said so "until the owner decides persistence". The owner
decided on 2026-10-07: persist the deltas in the daemon's state (option 1
of the four architect-cto offered: state overlay; the daemon writing
`config.yaml`; the client re-applying its changes; leave as is).

**What changed.** The Decision gains the persisted-overlay paragraph:
`<state>/trust-overlay.json`, owner-only and refused when not the
daemon's own or readable or writable by anyone but its owner; two lists, `added` (beyond
`config.yaml`'s `trust.allowed_peers`) and `revoked` (configured peers
revoked); the effective allowlist (configured ∪ added) ∖ revoked, derived
before the first connection is admitted, fatal above `MAX_ALLOWED_PEERS`
rather than truncated; the overlay normalised at load against the
configuration the daemon started with (a peer in both `added` and the
configuration leaves `added`; a peer in `revoked` but not configured
leaves `revoked`; the file rewritten when that changed anything), so an
operator's `config.yaml` edit between restarts is never undone by a stale
entry — the supplier review found that without the normalisation a peer
both configured and `added` would be answered `ok` on a revoke and stay
trusted; four set moves on the normalised lists; the file written whole
and renamed into place before the policy is published to the runtime and
before the set is answered, so a failed write changes nothing (audit
outcome `unwritten`), and a publish that fails after the write, or a directory sync that
fails after the rename, restores the previous overlay before the failed
answer — and when the restore fails too the set, an allow as much as a
revocation, is left ahead of the runtime and takes effect at the next
start, answered `Internal`, audited `failed`, logged (two filesystem
failures in a row; stopping the daemon instead was rejected); the store is a port the
composition takes at construction, supplied by the daemon and by the
embedded runtime alike;
`config.yaml` never written; a present overlay that does not parse,
names a peer in both lists, is not the daemon's own or is readable or writable by
anyone but its owner fatal, never skipped; a failed normalisation rewrite at load
fatal, since a stale entry left on disk could undo the operator's next
`config.yaml` edit. The overlay is durable authorisation in its own backup class:
backed up with the profile, never deleted to reset. `admin.trust.list`
reports `persisted: true` and a `source` of `configured | administered`
per row on a connection that negotiated IPC 2.3 or later; below it the
2.1 row shape is unchanged, because `LOCAL-IPC.md` §Version negotiation
makes a change to a closed shape a major once the first production build
spoke 2.0 and `trust-list` is `active` — so ADR-0017 is amended the same
day to let a closed result shape widen behind a new minor while the old
shape is served below it, and the row does that (`ipc/trust-list` 1.1.0:
`persisted` a boolean, `source` optional, with the minor that serves
each); the Rust mirror follows in the implementing PR. The Alternatives name the three rejected routes; the
Consequences and Security implications say the allowlist restarts as the
operator left it and what the file is.

**Not changed.** Endpoint enable/disable/default stays the runtime
overlay of 2026-09-28; persisting it is the carried item of plan §20 and
may reuse the file shape. The no-secrets rule: a PeerId is not a secret.
The never-auto-regenerate rule for the key.

**Where it lands.** The daemon's overlay store, IPC 2.3 and the Rust mirror are
p2p-network-dev's; the human client's trust copy and its settings read
are rust-ui-dev's ("until the transport daemon restarts" goes, and the
human client negotiates 2.3 so it never reads the stale 2.1 row); one
integration PR, p2p-network-dev integrating.

### Amendment 2026-10-08 — The ancestors of a private directory are judged with it

**Trigger.** p2p-network-dev's observation (GZCoord 01a119ce-b6fe, the
risk #192 carried at its line 69): the identity loader and every
private writer judge only the directory that holds the file —
`require_private_dir` (not a link, no group or other bit) and
`require_owned_private_dir_as` (the effective uid's) in
`crates/config/profile-config/src/persist.rs` — and no ancestor above
it. An account that can write any ancestor renames the private
directory away and puts its own in its place, mode and owner correct;
the loader then reads a key that account chose, or a writer puts the
key where that account reads it. IDENTITY.md promised owner-only
permissions and "filesystem/OS account protection at rest", and
neither it nor the threat model named the ancestors that protection
depends on. The same helpers serve the trust overlay and the profile
lock; the human store judges its directory through its lock.

**Decision.** The directory of every private file is judged with its
ancestors: every component of its canonical path, from its parent up
to `/`, is owned by root or by the daemon's effective uid and carries
no group- or other-write bit; a directory with the sticky bit set,
still root's or ours, is accepted whatever its write bits. A symbolic
link the configured path traverses is judged too: the link is owned by
root or ours and the directory holding it meets the same rule, its ancestors with it, since
whoever owns the link, or can write its directory, can repoint it as
surely as renaming the private directory; and the opens this note
lists below use the path that was resolved, not the configured text. The directory itself
keeps its stricter rule (not a link, no group or other bit, the
effective uid's). The configuration file's directory is judged the same
way — its ownership and write bits and its ancestors', not an owner-only
mode, since `config.yaml` is not secret — because `config.yaml` names
`identity.key_file` and `trust.allowed_peers`: an account that could
replace it would choose the key's directory (any accepted directory of
ours, another profile's among them) and admit its own peer, and
`ProfileConfig::load` opened it, at 67099004, with no judgement at all
(the re-review's finding). The file itself is opened without following a
final link and refused unless it is owned by root or ours with no
group- or other-write bit — readable by others is allowed, it is not
secret — since a group-writable file, a link of ours to a file another
account writes, or a file another account placed in a sticky
configuration directory meets the same reason (#224's review). The
resolved-path open holds for the key, read and write, the two private
writers (the overlay's write among them), the overlay's read, both
locks and `config.yaml`; the human store opens its file by its
configured path under the directory `HumanClientLock` judged, which
the carried item below covers. The walk runs once, in `require_private_dir` — the
`profile-config` helper the two private writers
(`write_private_atomic`, `create_private_exclusive`) call directly and
the identity loader and both locks reach through
`require_owned_private_dir_as` — on every call, a dozen `lstat` calls;
so the key on write and on load, the trust overlay through the
profile lock's judgement of the state directory before it is read, and
the human client's directory through `HumanClientLock`, get it with no
per-site switch. A failing ancestor or link is refused where the
directory's own rule refuses (at start for the key and the overlay),
naming the failing ancestor or link, its owner uid, its mode and the
rule it broke; a component that cannot be inspected is refused as
unresolved, not judged on the path's text (the stance
`LoadError::KeyFileUnresolved` already takes). No configuration
setting relaxes the rule.

**Why this shape.** The rule is not a check of the path at an instant;
it verifies the precondition under which the operating system makes
the swap impossible. In a sticky directory an entry is renamed or
unlinked only by the entry's owner, the directory's owner or root, so
an entry of ours under `/tmp` cannot be moved by another account — and
the ownership rule requires that sticky directory to be root's or ours,
else its owner could rename the entry. Root can do anything regardless;
any other owner of an ancestor can swap the directory whatever its
mode, so a non-root, non-self owner is refused even at `0755`. Links
are the one way an accepted canonical path could still be redirected,
which is why each traversed link and its directory are judged and the
resolved path is the one opened. When the walk passes, no account but
root and the daemon's can perform the rename or the repoint between
the check and the open, which is why no check-then-open race needs
answering.

**Alternatives rejected.** (b) No ancestor rule, the limit written into
IDENTITY.md and the threat model: leaves a promise the code cannot
keep, since "owner-only" says nothing an ancestor's owner cannot undo.
A configuration override that disables the walk: a knob that turns off
a precondition check is exactly what a hostile layout would ask for; a
refused layout is fixed with `chown`/`chmod`, which the refusal says.
Judging the canonical path alone: accepts a link another account owns
or can repoint, so it was widened to the links.

**Consequences.** Refused: a group-writable or shared home; a service
layout whose ancestor is owned by a deploy account other than the
daemon's (make it root's); a link on the path that another account
owns or whose directory another account can write. Unchanged: the
plain per-user layout (`/home` root's at `0755`, the home and
`~/.local/state` the user's), a container's root-owned tree, a sticky
`/tmp`. The rule speaks to local accounts: another host presenting the
daemon's uid over a network filesystem, or that filesystem's server,
is outside it, as disk theft is. Linux only — the effective uid is read
from `/proc`, so on every other target the writers now refuse as the
loader and locks did; they keep `UnsupportedPlatform`. A layout refused in the
field is reported to architect-cto as an observation and decides the
revisit; nothing is loosened ahead of one. Carried: the human store's
own directory helpers (`crates/human/store/src/store.rs`,
`create_private_dir` and `require_owner_only`) judge the directory
alone and reach no `profile-config` check; its directory is judged
when `HumanClientLock` is taken, before the store opens — routing those
helpers through the same funnel, and opening the store under the
directory as resolved, is rust-ui-dev's, named here.

**Propagation.** Security implications in the body; this note; the
log row; the digest entry. IDENTITY.md's at-rest sentence names the
rule it relies on; threat-model.md's private-key row cites it and a row
for the ancestor-or-link swap is added; configuration.md says which
layouts do not start. The code and its tests (a group-writable
ancestor refused, an other-writable non-sticky one refused, a sticky
world-writable one owned by root or us accepted, a sticky one owned by
a foreign uid refused, a foreign-uid owner refused at `0755`, a
root-owned `0755` one accepted, a link owned by us in a passing
directory with a passing target accepted, a link owned by a foreign uid
or held in a failing directory refused, an ancestor that cannot be
inspected refused as unresolved, a configuration file under a
foreign-writable or foreign-owned ancestor refused at load, a
group-writable `config.yaml` refused, a `config.yaml` that is a link
refused, the plain XDG layout as the control)
are p2p-network-dev's, on the same PR as this note.

**Closed 2026-10-08 (InterWeave #226, 36e6adc6, rust-ui-dev).** The carried item above is done: `HumanStore::open` checks the nearest existing ancestor with `profile-config`'s walk before creating anything, creates missing components one at a time, resolves a `..` after a missing component by text first, then judges the directory with `resolve_owned_private_dir` and opens the database and every companion (`-wal`, `-shm`, `-journal`, each checked as what is at its path, never followed) under the path that returns; a directory, ancestor or link that breaks the rule is refused as `StoreError::DirectoryNotPrivate`, naming it and the rule it broke, and a companion that is a link or not owner-only as `NotAFile` or `PermissionsTooOpen`. The body, the log row, the digest, the threat row and configuration.md read so.

### Amendment 2026-10-08 — The ancestor walk stops at the trust boundary the binding supplies

**Trigger.** rust-ui-dev's observation (GZCoord 01a11b1f-2246), while
routing the human store through the ancestor funnel on the desktop: the
2026-10-08 rule accepts a private directory only when every ancestor up
to `/` is owned by root or the effective uid with no group- or
other-write bit, and it binds every production binding, the Android
embedded runtime and its store included. On Android an app's private
directory sits under `/data` and `/data/data`, both `0771 system:system`
(AOSP `system/core/rootdir/init.rc`), reached through the `/data/user/0`
link — owned by uid 1000, not root and not the app's uid, group-
writable. The rule as written refuses every app-private directory
there: the human store, the trust overlay the embedded runtime keeps,
the profile lock. Not measured on a device (none attached; OEM layouts
may differ); the host-side store tests show the funnel refusing a
`0777` non-sticky ancestor, so `0771 system` is refused the same way.

**Decision.** The walk runs from the private directory's parent up to a
trust boundary the composition supplies to `profile-config`: the
directory above which the platform, not the account, owns the layout.
The boundary itself and everything below it are judged by the rule as
written (owner, write bits, sticky, links); nothing above it is. The
daemon and `transportctl` supply `/`, so on a Linux host nothing
changes. The Android embedded runtime supplies the app's own data
directory as the platform reports it (the parent of the files
directory the runtime is handed), never a hard-coded `/data/data/<pkg>`:
OEM layouts vary and are not ours to judge. Above that boundary the
platform owns and SELinux-confines the tree per app, and an app can
neither observe it reliably nor change it — the precondition the walk
verifies on a Linux host is the platform's guarantee there. The boundary is canonicalised once when it is
supplied and the walk stops at the canonical component equal to it —
the platform reports `/data/user/0/<pkg>` while the canonical path is
`/data/data/<pkg>` — and links traversed above it are not judged; links
on the path below the boundary are judged as before. A private
directory whose canonical path is not under the boundary at all — a
configured path elsewhere, or a link below the boundary resolving
outside it — is refused, naming the boundary: fail closed, never a walk
past it to `/`. The platform
creates the app's `files/`, `cache/` and `code_cache/` directories
group-writable (`0771`, the app's own gid; `ContextImpl` chmods them),
so a private directory under `files/` would still be refused for the
group-write bit: the embedded runtime therefore keeps its private
directories directly under the boundary, created by the runtime at
`0700`, never under those platform directories. Chmodding `files/` was
rejected (the platform may restore it); accepting group-write for the
effective gid was rejected (shared-uid packages hold the same gid, and
it would need its own justification). The `config.yaml` directory walk
takes the same boundary.

**Alternatives rejected.** Accepting uid 1000 (`system`) as a trusted
owner beside root: it would also need the group-write bit accepted for
gid 1000 and a table of modes OEMs may vary — the boundary says the same
without enumerating the platform. Leaving the rule and refusing on
Android until a measured exception exists: a rule the platform cannot
meet is a rule nobody runs, and the first Android package (plan §20) would be
built against it.

**Consequences.** No code change on a Linux host; the parameter in
`profile-config`'s resolve functions and the daemon's `/` are
p2p-network-dev's, landing with the Android binding's first package
(plan §20, Stage 17), not before — nothing ships refused today. The store side is
rust-ui-dev's. The refusal text names the boundary when the component
that broke the rule is the boundary itself. The threat model's residual
for the ancestor-swap row names the Android trust: what sits above the
boundary is the platform's to protect.

**Propagation.** Security implications in the body; this note; the log
row; the digest entry; configuration.md's private-directory paragraph
(the Android sentence); threat-model.md's ancestor-swap row (the
boundary in the control column, Android in the residual); IDENTITY.md's
at-rest sentence names the boundary.

### Amendment 2026-10-08 — A group of one is the owner's own

**Trigger.** p2p-network-dev-01's observation (GZCoord 01a11c0b): the
ancestor rule of the same morning refuses any group-writable ancestor
whoever is in the group. Under umask 002 — the user-private-group scheme, documented and
supported, whichever release's login applies it — directories a
user creates are `0775` in their own private group, of which they are
the only member, `~/.config` and `~/.local/state` among them; the
daemon, `transportctl` and the human client would refuse such a
profile, naming `~/.local/state` as "group- or other-writable and not
sticky", where no other account can write it. Measured: under umask
002, 56 tests at 36e6adc6 fail on tempfile's `0775` directories, 50
naming the rule; under 022 they pass. This host's shells run 022.

**Decision.** A group-write bit — on an ancestor, on a traversed link's
directory, or on `config.yaml` itself (one predicate for both clauses,
so they cannot diverge) — is accepted when the group is the PRIVATE GROUP OF THE DAEMON'S
EFFECTIVE USER — never of the directory's owner, since a root-owned
`0775` directory in group `root` would otherwise pass while accounts
with primary gid 0 exist: the group's name equals that user's name, both
read through the name service (the `getpwuid_r` / `getgrgid_r` family, NSS-
backed, through nix's `user` feature in safe Rust — never `/etc/group`
read by hand, which misses NSS sources), the group's member list is
empty, and the directory or file carries no extended access ACL: with a
POSIX ACL present the group bits are the ACL mask, not the owning
group's grant, and a named entry granting another account write hides
behind a group-write bit, so the presence of the `system.posix_acl_access`
attribute refuses the bit (the retired reviewer's thread on #231, judged
real). POSIX access ACLs are what is inspected — `ENODATA` and `ENOTSUP`
both read as no ACL, so a filesystem without ACL support is not refused
for that — and a network filesystem's own ACLs (NFSv4) are outside the
local-account threat, as the threat row says of network filesystems. A read that cannot be completed, or that answers no such user or
group, REFUSES, with the detail "group-writable; whether group <gid> is
the daemon user's private group could not be read". Other-write stays
refused unless sticky; the private directory itself stays owner-only
(`0700`, no bit for anyone): the predicate is about what others may
write above and around it. The rule's premise — no account but root and
ours can rename the directory — holds for a group of one with two
residuals the rule accepts as root's acts (the review of this note):
an account that holds the gid some other way root grants it — a
PRIMARY group set by `useradd -g`, which `gr_mem` never lists and no
name service enumerates reliably (sssd without enumeration), a group
password in `gshadow`, membership a later NSS source grants — so the
predicate does not try to see it; and a name service that answers falsely, trusted as root is.

**Alternatives rejected.** Leaving the rule and making the tests
independent of the umask: a supported setup could not start InterWeave,
and the refusal read as an attack where there was none. The primary-gid
test alone ("gid equals the owner's primary gid"): Debian's traditional
scheme gives every account primary gid 100 `users`, so a directory
every user can write would pass. Numeric gid = uid: `useradd` falls
back to the next free gid when the uid is taken, so the name equality
is the user-private-group convention and the thing to test.

**Consequences.** Code: p2p-network-dev's, on #228 or the next batch —
the predicate in `judge_ancestor`, `judge_link`'s directory and
`open_guarded_as`, a fake name service for the unit tests (a `0775`
directory in our private group accepted; a shared group refused naming
it; gid = uid with differing names refused; a name-service miss refused
as unreadable; a root-owned `0775` ancestor in group `root` refused,
naming the group — the test that pins the daemon's-user scoping against
a directory-owner reading; a `0775` directory in our private group with
an access ACL granting another account write refused, naming the ACL), the real lookups tested against `id -un` /
`id -gn` and a gid with no entry. The test suites set their tempdir modes explicitly
(a test that depends on the host's umask is fragile under either
ruling). Until the code lands, a user-private-group account under umask
002 is refused on main: a defect at writing, affecting no host here.

**Propagation.** The rule clause at every site (body, log row, digest,
IDENTITY.md, the threat row, configuration.md) and the `config.yaml`
file clause carry the predicate by reference; the predicate is stated
once, in Security implications.

### Amendment 2026-10-08 — The name-service read is bounded

**Trigger.** p2p-network-dev-01's question (GZCoord 01a11e60) after the
review of #228 raised it as a risk: since "A group of one is the owner's
own", a group-writable ancestor or `config.yaml` makes profile-config
call `getpwuid_r` and `getgrgid_r` through NSS. With an sssd or LDAP
source that hangs, those calls block the daemon's start — and the human
client's lock — with no bound. Under umask 002 on a user-private-group
host the predicate runs on every start, so the exposure is the normal
layout, not an edge. The amendment had promised that "a read that
cannot be completed refuses"; a read that never completes and never
refuses is fail-stuck, not fail-closed.

**Decision.** The predicate's two name-service reads run on a helper
thread under one deadline, `NSS_READ_DEADLINE` = 5 s — a constant in
profile-config beside `DAEMON_LOCK_WAIT`, not a configuration knob: a
name service answers in milliseconds or is broken, the common NSS
clients' own timeouts sit near 10 s, and the service manager's start
budget far above. On expiry the predicate REFUSES with the existing
detail and the cause — the string the code emits, "group-writable;
whether group <gid> is the owner's private group could not be read: the
name service did not answer within 5s", where "the owner" is the account
the process runs as (p2p-network-dev-01's term, kept because the same
predicate serves `transportctl` and the human client, for which "daemon
user" would be wrong; the body's group-of-one clause names the owner the
same way, once, and the prose sites use the term);
the helper thread is left to finish or leak. The predicate runs wherever
a private directory is resolved or `config.yaml` is loaded: at start (the
daemon, `transportctl`, the human client's lock and store, every
`ProfileConfig::load`) and on every later private write —
the trust overlay's `admin.trust.set` in a running daemon among them
(the review of this note) — so "once per start" was false; each such
operation is refused, and at most one read is
outstanding per process: a caller that finds an earlier read outstanding
does not spawn a second but waits for it, up to the deadline measured
from its own request, then refuses with "an earlier name-service read
has not returned within 5s"; one budget per caller — the wait and the
caller's own read together end at that deadline, and a caller that
finds the guard taken again waits again on what remains — so the
slow-then-hung case refuses at 5 s too, not at 5 s plus a fresh 5 s; a
healthy concurrent read (the human
client's store beside a private write; callers nobody has enumerated,
so no "they never overlap" is promised) succeeds after the first
returns, a hung one costs one leaked thread and every caller refuses
within its own deadline (p2p-network-dev-01's observation 01a11e77: a
refuse-at-once rule made two healthy parallel tests refuse each other,
257 runs of 300). Those
refusals last until the abandoned read returns — the guard clears when
the thread does, so a recovered service is read on the next operation —
or the process restarts; while they last, an `admin.trust.set` is
refused and not persisted, so an operator restarts the daemon rather
than waiting on a read that may never return. The deadline wraps the `NameService` trait calls inside
the predicate, not the real `HostNames`, so a unit test with a blocking
fake proves it: a name service that sleeps past the deadline yields the
refusal naming the deadline; one that answers in time leaves every
verdict as before.

**What the deadline bounds** (the retired reviewer's thread on #239,
judged real): each READ, not the operation. The walk calls the predicate
once per group-writable, non-sticky directory it judges — the resolved
path's depth up to the boundary, re-judged at each traversed link (at
most 40) — and `ProfileConfig::load` once more for a group-writable
`config.yaml`; every call starts its own budget, nothing is reused, and
the operation stops at its first refusal. So an operation whose earlier
reads answer slowly before one hangs may take a multiple of 5 s: a
three-deep group-writable home with two answers at 4.9 s and a third
hang refuses near 15 s. The promise is the finite bound, closed and
named, never "within 5 s" for the operation; carrying one deadline
through the operation would change six signatures for a case a hung
service rarely produces (two slow answers, then a hang), and an
implementation MAY instead reuse one answer for the same (euid, gid)
within a walk, which makes the common one-group path one read.

**Alternatives rejected.** Accepting the hang as the host's ("a hung
name service hangs logins too"): true, and it restates the amendment's
promise as fail-stuck; an operator reading a daemon that never starts
learns nothing, where a refusal names the directory service. Deciding
from a cheaper fact first (the passwd entry gives the primary gid and
the user name in one call): one call fewer, the same hang.

**Consequences.** Code: p2p-network-dev's — the deadline in
`owners_private_group`, the constant, the blocking-fake test are on
#236 at 6cb59136, and the one-outstanding-read guard
(`NSS_READ_OUTSTANDING` behind `NameService::outstanding()`, cleared by
a `Drop` when the thread returns, each test service with its own flag)
at f8b8aa33 and d44111e4; the wait-then-refuse form, one budget per
caller, at 1693dd82 (a `ReadGate` — busy flag under a mutex, a condvar
waking waiters, the helper thread's `Drop` giving it back — and the
three-case test: held read refused at its deadline, second read during
the hold refused at its own deadline naming the earlier read, third read
succeeding once the hold is released in time). Until #236 lands on main, a hung name service blocks
the start and every overlay write there: a defect at writing,
affecting no host here. Under the deadline, a host
whose directory service is down refuses to start InterWeave for a
user-private-group account until it answers; the refusal says so.

**Propagation.** The body's predicate clause (Security implications),
this note, the log row, the digest bullet and `resource-limits.md`'s
table row; IDENTITY.md, the threat row and configuration.md carry the
predicate by reference and change only in the term — "the owner's
private group" where they said "the daemon user's".

### Amendment 2026-10-10 — The Android availability choice is the trust overlay's sibling

ADR-0041's amendment of the same day puts the person's Android stay-reachable choice where trust's administrative changes already live: a persisted overlay in the profile's state directory under the trust boundary, owner-only under this record's rule, never a rewrite of `config.yaml`. The Decision's overlay sentence names it as the trust overlay's sibling so the rule — authored files are never rewritten by the daemon or the host; a runtime-made change is an overlay in state — is stated once for both. Built (InterWeave #254): `<state>/availability-overlay.json`, owner-only, exactly `{"availability_mode": "stay-reachable"}`, read through the private reader shared with `trust-overlay.json`; an untrusted present overlay refuses the host's start, as the trust overlay's does.

### Amendment 2026-10-11 — Admin endpoint changes are a persisted overlay in the state directory

Plan §20 gate (e) taken (architect-cto's ruling of 2026-10-11 on
p2p-network-dev's proposal, DECISION 01a12935-2f9e-74c2-a89e-0b44e93d4493).
The Decision said, since 2026-09-28: "Endpoint enable/disable/default
changed over administrative IPC is a RUNTIME OVERLAY over the configured
state, never written back to `config.yaml`, and does not survive a
restart", and since 2026-10-07: "Endpoint changes stay the runtime
overlay above; the same file shape is available to them when their
carried item is taken (plan §20)". Both sentences are replaced.

What changed:

- `admin.endpoints.set_enabled` and `set_default` are a PERSISTED
  OVERLAY, `<state>/endpoint-overlay.json`, the trust overlay's sibling:
  the same private-file rule, trust boundary, reader, writer and
  failure model. The reason is the owner's of 2026-10-07 applied to the
  neighbouring surface: an operator's disable undone by a daemon
  restart is the surprise the trust decision ruled out.
- The shape, exactly: `{"enabled": {<endpoint>: <bool>, …}, "default":
  <endpoint> | null}` — deltas against `config.yaml`; `enabled` always
  present; `default` present only when it differs from the configured
  default, `null` meaning no default where `config.yaml` names one.
- Normalised at load, rewritten when that changed anything, the
  rewrite's failure fatal: entries equal to the configuration or naming
  an endpoint it no longer has leave. The default/disabled interaction
  is a predicate, not a case list: the effective default is enabled or
  there is none, and normalisation never undoes a disable, only a
  default — both judged on the EFFECTIVE state after the deltas: the
  default that would apply (the overlay's if present, else the
  configured) and that endpoint's enabled state (its overlay entry if
  present, else `config.yaml`'s). An effectively disabled default that
  is the configured one becomes `default: null` (the owner's
  2026-09-28 rule, disabling the default clears the default, applied
  at load); one that is the overlay's leaves, and the configured
  default applies, judged the same way. An effectively enabled default
  stays: `{"enabled": {"X": false}, "default": "Y"}` with X the
  configured default keeps Y, and `{"enabled": {"Y": true}, "default":
  "Y"}` with Y disabled in `config.yaml` keeps Y (the blind review's
  two cases). A member named twice is refused, never last-wins; the
  file is read under a size constant the store names. Each rewrite
  logs a warning naming the entry. Set-time behaviour is unchanged, except the composed-profile refusal
  in the bullet below:
  `set_default` refuses a disabled or unknown endpoint, and
  `set_enabled(false)` on the default clears it, the one write carrying
  both deltas.
- Fatal at start, never skipped, when present and untrusted or
  unparseable: a skipped overlay re-enables what the operator disabled.
  Backed up with the profile; never deleted to reset.
- The composed profile is validated as `config.yaml` is (added in the
  landing PR from InterWeave #261's review F1, which falsified the first
  draft's "no analogue of the `MAX_ALLOWED_PEERS` bound since endpoint
  names are `config.yaml`'s and bounded by its validation":
  `directory.max_advertised` and the Android lease endpoint read the
  ENABLED set, so validation bounds the configured set, not the composed
  one). A set the next start would refuse is refused `InvalidArgument`,
  nothing written; at start a composed profile that fails validation is
  fatal naming the overlay and the rule, `ProfileInvalid` on the
  embedded runtime. Normalising at load instead — dropping enables until
  the profile validates — was rejected 2026-10-11: it would choose for
  the operator which enables survive, the truncation the trust decision
  ruled out, and a conflicting disable has nothing to drop.
- `admin.endpoints.revoke` and leases stay runtime-only: a lease is a
  session's.
- Every production binding supplies the store under its own state
  directory, the embedded runtime's never written (Android has no
  administrative surface); a store-less runtime is test-only.
- IPC: `endpoint-list`'s `persisted` member is a constant `false` in the
  2.0 row, so reporting the truth widens a closed result shape and goes
  behind a new minor, 2.5, with the 2.0 row served below it (ADR-0017
  A 2026-10-07), as the trust row's `persisted`/`source` went behind
  2.3. No `source` member: every endpoint is configured, what is
  administered is its state; a per-row source is a later widening if a
  reader needs it.

Alternatives: re-carrying the item once more, which gate (e) allowed —
a decided shape left unbuilt a third time; and a per-row `source`.
Consequences and Security implications name the overlay beside the
trust overlay; `configuration.md`'s state table gains its row and the
private-file list its name; the failure model and the threat model gain
its fatal conditions and its row.

Landing with the pull request this note lands in
(`develop-qzapp/p2p-network-dev-01/feat/endpoint-overlay`, the store,
normalisation, write path, the 2.5 row and the contract's minor); the
restart test that is gate (e)'s evidence is named in §20's closing
record.

### Amendment 2026-10-15 — A group of one may list its owner

**Trigger.** p2p-network-dev-02's observation (GZCoord 01a13d96) from
rust-ui-dev-01's Pixel 9a run of gate (d): the walk refused the app's
own `files/` (`0771`, group `u0_a271`, the process `u0_a271`). Bionic's
`getgrgid_r` (AOSP `libc/bionic/grp_pwd.cpp`, `init_group_state`) sets
`gr_mem[0] = gr_name` for every group, so no group ever has an empty
member list there, and the 2026-10-08 predicate refused every
group-writable directory on Android, the app's own group included.

**Decision.** The member-list test is "names no account other than the
owner": the list's purpose is to show other accounts, and the owner's
own name admits nobody. A Linux host's empty list and bionic's
one-member list both pass; any other name refuses as before; the two
residuals (a primary gid root grants, a lying name service) are
unchanged. Consequence on Android: the app's `0771`
`files/` passes the predicate (its group is the app's own group of
one); `cache/` and `code_cache/`, `02771` in the app's cache group,
are still refused; the embedded runtime still keeps its
private directories at `0700` directly under the boundary, for the
platform's ownership of those directories (it may restore their modes
and writes its own files there), and gate (d) pins that layout rather
than a refusal. **Not added:** "on Android every group-writable
directory is refused" — false under this reading.

**Propagation.** The body sentence and the layout sentence in Security
implications; this note; the log row; the digest entry; the threat
row's residual column keeps its text (the boundary, not the group,
is its subject).

### Amendment 2026-10-20 — A profile-format marker in the state directory refuses a build whose profile format is older than the profile's

**Trigger.** rust-ui-dev-02's measurement for Stage 19's rollback row
(GZCoord OBSERVATION 01a15837): the Stage 13 build on the previous-build
axis (tools/ci/previous-builds.txt, 45ba3928), started on the tree this
build leaves, starts and serves the same PeerId with every file
byte-identical — and ignores the trust overlay and the endpoint overlay,
which it has never heard of: the endpoint this build disabled reads
enabled, the peer this build revoked is allowed again, nothing on
screen. A strict format refuses a newer version of a file it knows; it
cannot refuse a file it does not know. human-client-packaging.md §7
ruled this out only for the PeerId.

**Decision.** A profile-format marker in the state directory, with what
a build writes (config.yaml is the person's and never written by a
build, so no field of it can carry this): `<state>/profile-format.json`,
`{"profile_format": N}`, owner-only 0600, atomic like the overlays and
refused like them when it is another account's, a link or not that
shape. Every loader through profile-config refuses to start when N is
above its own, naming the file, both format numbers and that a newer
build wrote it — the file holds no build identity, so it cannot name the
build — and writing nothing, the check running before the lock, the
overlays' normalisation rewrite and any directory creation;
claude-channel, which writes nothing, reports the refusal in its status
as it reports a profile error today. The profile's state writer raises N
to its own before it serves: the daemon, and on Android the embedded
host (there is no daemon there, and the Android profile holds the
availability and endpoint overlays an older build would ignore); an
absent file reads as 0; a build never lowers N; the marker is backed up
with the profile and never deleted to reset, since deleting it removes
the protection. An older build with the same N starts as before: the
rule fires on the format number, not on build age. N starts at 1 with
the marker's build; a change that adds an artefact an older build would
silently ignore bumps it in the same change, and that change's review
checks the bump. The store's user_version refusal stays. Builds before
the marker are unprotected and named. Refused: accepting the gap and
recording it (a page sentence does not hold a trust failure that shows
nothing on screen); per-artefact tricks that depend on every author
knowing the rule (the marker is that rule in one field). The code is
p2p-network-dev's (profile-config, the daemon), supplied onto
rust-ui-dev's Stage 19 branch; the rows are rust-ui-dev's (release.rs:
the old axis build on a marked tree, recorded as unprotected; this build
refusing a marker above its own with nothing written).

**Propagation.** The Decision paragraph; this note; the log row; the
digest entry; human-client-packaging.md §7 gains the downgrade rule
beside its PeerId sentence; the release page's downgrade sentence
(language-culture-en) follows from §7. Follow-up, with the implementing
change: configuration.md's state-class table gains the marker's row
(back up: yes; safe to delete: no — reads 0) and its owner-only list
names it — done with that change (p2p-network-dev's supply
0ab7ce1f..f5183386 onto rust-ui-dev's Stage 19 branch), which also
fixed three facts the Decision paragraph now carries: the load-time
check judges the file and leaves the directory to the lock; the raise
is under the lock after the runtime's start, so a refused start writes
nothing; the marker is re-read after the lock.

### Amendment 2026-10-21 — The endpoint overlay carries the endpoints added through the administrative method, an authored endpoint's advertise delta, and the composed-profile check asks for one enabled identity

ADR-0061 makes a user identity a configured EndpointId of the node with
its own card, several on one phone, created through the administrative
boundary. Registration stays configured-only (ENDPOINTS.md), and this
record keeps `config.yaml` authored and unrewritten and pinned the
endpoint overlay to `{enabled, default}` (A 2026-10-11), so an endpoint
the person adds had no home: #335's blind review named it (F29). Ruled:
the overlay gains an `added` member holding each added endpoint's
definition — the fields a configured endpoint has in `config.yaml` —
beside the enabled and default deltas, under the overlay's every rule
(owner-only, atomic, trust boundary, normalised at load); added and
authored endpoints together obey the profile's 64-endpoint bound
(`MAX_ENDPOINTS`; ENDPOINTS.md's table row, which once read a default
of 16 no key held, now says 64). The method itself is
p2p-network-dev's, an IPC minor under ADR-0017.
Round 11 of #335's review (F32) read the member against the paragraph's
other sentences: normalisation now judges "configured" as authored and
added together, so a disable or a default of an added endpoint is not
undone at restart; an `added` id that `config.yaml` also authors fails
the load by name; the no-`source` sentence and the two Android sentences
say that an added endpoint is configured and that the embedded host
writes `added` through the availability overlay's seam.
Round 14 (F47, F51) added two more: an `advertise` delta for an
authored endpoint — the one authored field the overlay may change,
written once by the human client at its first Stage 22 open so that
the authored `human` identity stops being advertised without
`config.yaml` being rewritten — and the composed-profile check, which
asked for the embedded runtime's lease endpoint to be enabled and now
asks for one enabled identity, authored or added, so that an authored
identity can be disabled once another is enabled (ADR-0061 decision 7).
Round 15 (F52, F56) named the writers: `admin.endpoints.set_advertise`
on the desktop, the embedded host on Android (its member list gains
`advertise`), the human client asserting the delta at every open rather
than once, and `advertise` described as a second authored field beside
`enabled`, not the only one.
Round 17 (F62): the client asserts the delta before it takes the
identity's lease, at every acquisition of that lease, so no window exists
in which a listed-and-leased identity answers a directory query.

### Amendment 2026-10-21 — A bootstrap-peers overlay holds the addresses a person adds (ii)

ADR-0062 (the owner's direction of 2026-10-21: the Android app must
have a way to define bootstrap addresses) gives a person on either
platform an add-a-peer-by-address action through the administrative
boundary. The authored file stays unrewritten, so the addresses need an
overlay of their own: `<state>/bootstrap-overlay.json`, `{"peers":
[<multiaddr-with-peer-id>, …]}`, under the trust overlay's every rule,
normalised at load (a duplicate of an authored entry leaves, an entry
outside the grammar fails the load by name), counted with the authored
entries against the static-bootstrap provider's 64. The static provider
reads it beside the authored entries and emits both with configured
provenance — the composition building the provider from the overlay
alone when the profile authors none, an authored `enabled: false`
refusing the add — and a composed count above 64 at start is FATAL
naming the overlay, never truncated; nothing of trust moves. The methods are p2p-network-dev's,
an IPC minor under ADR-0017, as the endpoint overlay's were.

### Amendment 2026-10-28 — The effective allowlist is the operator's list, and the admission set is derived from it and every endpoint's overlay set

ADR-0067 decision 6 makes trust per endpoint and keeps three sets
apart: this record's list is the operator's, written by an
endpoint-less trust call and by nothing an identity trusts; an
identity's set lives in the endpoint overlay, which gains per-endpoint
`inbound` and `outbound` members beside `added`, `enabled`, `default`
and `advertise` (keyed by EndpointId; an entry for an endpoint neither
authored nor added leaves at normalisation, a PeerId that fails the
grammar fails the load by name), written by the human client for every
identity, the authored first identity's seeded at the client's first
run on the release that builds it, and never inherited; and the
admission set at the connection is derived by the transport at load
and on every write to either overlay as the union of the operator's
list and every endpoint's overlay set (an identity's, or any endpoint
the operator gave one), bounded as one set by the FATAL bound
above. An endpoint that is no identity reads the operator's list
unless it carries an authored subset. Two drafts were rejected in
review: an identity that inherited the list (the authored first
identity had no subset and `config.yaml` is never rewritten, so it saw
every peer any other identity trusted), and a list the client kept
equal to the union of the identities' sets (an operator's endpoint-less
allow could not survive beside it, and an inheriting agent endpoint
saw every peer a person trusted in an identity). Propagation: the
allowlist sentence, the endpoint overlay's shape and normalisation
sentences; this note; the log row; the digest entry.

### Amendment 2026-11-22 — The endpoint overlay's trust sets are two top-level maps an endpoint is in both of or neither, an added entry carries no trust field, and the sets' rows are bounded together

The builder of Stage 22's trust batch asked, before writing the loader,
what the amendment of 2026-10-28 had left open about the endpoint
overlay's `inbound` and `outbound` members. Four things were ruled and
the body now says them.

The two are top-level members of the file, each a map from EndpointId
to a list of PeerIds written sorted with no PeerId twice. `[]` is a set
the endpoint owns and that is empty, which is what an added identity is
given at its add; an absent id is no own set, and the endpoint reads
its authored subset or the operator's list. An id stands in both
members or in neither, and a file naming it in one alone fails the
load: every writer writes both (the trust methods' endpoint dimension
has no way to write one), so one alone is a hand edit whose meaning for
the other direction nobody decided.

An `added` entry does not carry the `inbound` and `outbound` policy a
configured endpoint has in `config.yaml`. The amendment of 2026-10-21
had said an added entry is "the fields a configured endpoint has in
`config.yaml`", which was written before trust was per endpoint; kept
whole, an added entry could carry a `static_subset` beside an overlay
set, and the effective-set order (own, authored, inherited) would have
had to say which of the two an added endpoint's "authored" one is. Its
trust is its overlay set alone.

The rows of all endpoint sets together, both members counted, are
bounded at 4 × `MAX_ALLOWED_PEERS` (16384): FATAL at start past it, and
a write that would cross it refused with nothing written. Each set and
the admission set were already bounded by `MAX_ALLOWED_PEERS`, but the
file was not: 64 endpoints with two full sets each is 524,288 rows,
about 29 MiB read at every start and rewritten whole at every trust
act. Four full sets' worth is far above what a person's identities
hold and keeps the file near one mebibyte. The bound is this record's
author's, taken with the ruling and not put to the owner; the byte
bound that follows from it is the loader's, derived in code.

What the loader answers to a file that breaks these was settled with
its builder once the loader existed, and the body says it: an `added`
entry that carries an `inbound` or `outbound` field fails the load,
naming the member; a list that names a PeerId twice fails the load,
naming the member, the endpoint and the peer; a list that is unsorted
and without a repeat is read as the set it names, with no rewrite at
load, and is written sorted at the file's next write. Nothing is
rewritten for a refused file. The body had said since 2026-10-21 that
an `added` id `config.yaml` also authors fails the load by name; the
same now holds of an `added` alias that an authored entry or another
added one holds. Dropping the added entry was the alternative and was
refused: it would lose that identity's sets silently, where a refused
start names the entry and leaves both files as they were.

### Amendment 2026-11-24 — An added entry whose id stands in neither trust member fails the load

The blind review of the trust batch found a file the amendment of
2026-11-22 had not ruled on: an `added` entry whose id stands in
neither `inbound` nor `outbound`. As the gap was found, the loader
accepted it, the entry took the default an authored endpoint has, and
its route admitted the operator's list; the first trust act on that
endpoint then seeded its set from the whole of that list. No writer
produces the file: the add writes `[]` in both members, and no add
method was served when it was found, so only a hand edit reached it.

Two sentences of the body met there. It said an added entry's trust
"is its set in the two members below and nothing else", and it said
"an absent id [is] no own set", after which an endpoint reads its
authored subset or the operator's list. The second was written for an
authored endpoint, whose configuration says what it reads when the
overlay holds no set for it; an added endpoint has no such
configuration, so for it the absence has no reading that the first
sentence allows.

The file is refused at load, the refusal naming the id, and nothing is
rewritten. Reading the entry as `[]` in both members and writing it so
was the alternative and was refused: it is the safe value, but the
loader would then repair a hand edit, which it does for no other
refused shape of this file (an id in one member alone, a trust field on
an added entry and a repeated PeerId each fail the load), and an
operator who removed the two entries by mistake would find the
identity's trusted peers gone with nothing said. Reading it as
inheriting was refused outright: it widens an identity to every peer
the operator trusts.

### Amendment 2026-12-13 — Stage 22's artefacts owed no raise of the profile format: the build before them refuses every member that reaches them

Stage 22 (ADR-0061, ADR-0067) added the endpoint keys under
`<state>/endpoint-keys/`, the `key:` member of an endpoint entry in
`config.yaml`, and the endpoint overlay's `inbound`, `outbound`, `added`
and `advertise` members with ids derived from those keys, and left
`PROFILE_FORMAT` at 3. The 2026-10-20 rule asks for a raise "in any
change adding an artefact an older build would silently ignore", and no
record said why none was made. This amendment is that record, taken
after the fact, and the reading of the rule it rests on: the question is
the effect, on a profile the newer build has served. A file an older
build reaches only through a member it refuses owes no raise.

**What was run** (architect-cto, 2026-12-13, one host, x86_64 Linux):
the two published archives, `interweave-0.4.0-x86_64-unknown-linux-gnu`
(`transportctl 0.4.0+1b285844952b`) and
`interweave-0.5.0-x86_64-unknown-linux-gnu`
(`transportctl 0.5.0+bdb6095d0ca4`), each hashing to its published
`.sha256`. The `v0.5.0` programs made a profile (`identity init`,
`endpoint init --alias claude`, an entry `key: <id>.key`), its daemon
served it, and `transportctl` changed it into four states. On a copy of
each state the `v0.4.0` daemon was started three times: on the
`config.yaml` `v0.5.0` read, on one rewritten by hand to `id: claude`,
and on one rewritten to `id: <the derived id>`. The marker read 3 in
every state.

| State `v0.5.0` left | `key:` entry | `id: claude` | `id: <derived id>` |
|---|---|---|---|
| served, nothing changed (one key file, no overlay) | refused | **started** | refused |
| `endpoints disable claude` (overlay `enabled` names the derived id) | refused | refused | refused |
| `trust allow <peer> --endpoint claude` (overlay `inbound`, `outbound`) | refused | refused | refused |
| `trust allow <peer>` alone (`trust-overlay.json`, the shape `v0.4.0` knows) | refused | **started** | refused |

The refusals, as `v0.4.0` printed them:

- the `key:` entry: `the profile document is not a valid profile:
  endpoints.entries[0]: unknown field `key`, expected one of `id`,
  `enabled`, `advertise`, `allowed_client_kinds`, `inbound`, `outbound``;
- a derived id anywhere `v0.4.0` reads an EndpointId, in `config.yaml`
  or the overlay: `leading byte 0x31 is outside the grammar` (every
  derived id begins with `1`, and `v0.4.0`'s EndpointId grammar does
  not), from the overlay as `the runtime: the endpoint overlay does not
  parse`;
- the overlay's own sets: `the endpoint overlay does not parse: unknown
  field `inbound`, expected `enabled` or `default``.

The two starts are the cases where no Stage 22 artefact has an effect.
In both the person had rewritten `config.yaml` to an entry of their own
naming, `v0.4.0` listed `claude` enabled and default as that file says,
the operator's allowed peer was listed as `administered` in the second,
and the state directory after the run held what it held before, the key
file included. An unreferenced key file is what the fleet's cutover
leaves beside a running `v0.4.0` when keys are minted ahead of the
update, and that is the first row's start. The control: `v0.4.0` on a
profile only it had touched started, so a refusal above is the
profile's and not the host's.

**What follows.** No raise was owed, and none is asked for now. A raise
in a later change would add nothing against `v0.4.0`, which already
refuses, and the cost of the one not made is the wording: `v0.4.0` names
the member it does not know, where the marker would have said that a
newer build wrote the profile and to start that build or a later one.

**Read, not run.** The `added` and `advertise` members, which
`transportctl` has no verb for: `v0.4.0`'s overlay is
`deny_unknown_fields` over `enabled` and `default` alone
(`crates/config/profile-config/src/endpoint_overlay.rs` at the tag), the
refusal measured for `inbound`. The human store: `v0.5.0` writes
`user_version` 18 into the same `human.sqlite`, and `v0.4.0`'s `migrate`
refuses anything above its 13 ("newer than this build's 13; refusing to
downgrade", `crates/human/store/src/schema.rs` at the tag). Android,
where the document is the app's: once the first identity's key is sealed
it names that identity by `key:` (form 2,
`crates/config/profile-config/src/provision.rs` at `v0.5.0`), the
first-run form before it names no endpoint, which `v0.4.0` refuses for
its Android endpoint `human` not being a configured one
(`AndroidEndpointNotEnabled`), and the platform refuses the older
package over the newer.

**Not verified.** What a refused `v0.4.0` start wrote before it refused
at the overlay (the lock was taken by then; the state was listed only
after the starts that succeeded); the desktop client and
`interweave-human` of `v0.4.0` on these trees, which load through the
same `profile-config`; any build between the two tags.

**The releases before `v0.4.0`** are at format 3 too (`v0.2.0`,
`v0.3.0`) and were read, not run: at both tags the endpoint entry and
the endpoint overlay are `deny_unknown_fields` over the members
`v0.4.0` has, and `EndpointId` refuses the same leading byte, so the
refusals above are theirs as well; their stores are at 10 and 13.
`v0.1.0` is owed nothing (ADR-0065 A 2026-11-05).

`v0.4.0` has no code that names `endpoint-keys` (grep at the tag): it
refuses no key file, it never opens one. What it refuses is each member
through which a key file would have an effect.
