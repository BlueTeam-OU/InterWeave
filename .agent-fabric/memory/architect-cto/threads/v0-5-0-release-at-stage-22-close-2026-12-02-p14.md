---
role: "architect-cto"
class: threads
topic: "v0-5-0-release-at-stage-22-close-2026-12-02-p14"
description: "Stage 22 close, part 14 (2026-12-13): v0.5.0 tagged, release run green, page published and verified; what the plan record must say and what is still owed; p13 is full"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - db35904dba3b4663
---

## Stage 22 close, part 14 (2026-12-13): v0.5.0 tagged, release run green, page published and verified; what the plan record must say and what is still owed; p13 is full

Continues [[v0-5-0-release-at-stage-22-close-2026-12-02-p13]].

**v0.5.0 is out, 2026-12-13.** Measured by me:
- tag object 67f19d6da on bdb6095d0; `tools/ci/release_verify_tag.sh
  v0.5.0 bdb6095d0…` exit 0, signer 7FB9C27B…BC9B4F61 (the pin's);
- Release run 49060862134: six jobs green (release tag, archive,
  archive runs at glibc 2.35, apk build, apk signing after the owner's
  approval of the `release` environment, publish); page published
  06:19Z, not a draft, eight assets;
- sha256 of the archive, the APK and the Android notices check; both
  minisign signatures verify against `packaging/release-keys.toml` on
  main; `gh attestation verify` exit 0; `apksigner verify` exit 0 and
  the APK's certificate equals v0.4.0's.

**Owed by me now (j953, then j1080):** the plan record on a NEW branch
off main, in the shape of v0.4.0's paragraph (p12 item 3), saying the
Android update in place was not run on the owner's word of 2026-12-12
(the app is on the two test phones only); the `LOCAL-IPC.md:216` label
fix on that branch; then j1097's contract commit (see
[[j1097-admin-status-kademlia-block-3-1-2026-12-13]]). Known at the tag
and worth a line in the record: Hide conversation does nothing to the
Chats list in the windowed mode, same code as v0.4.0
([[hide-leaves-chats-list-ruling-2026-12-13]]).

**Asked:** REQUEST 01a26e12-9a93 to rust-services-dev-01 for the bridge
run from the tagged archive (three endpoints with alias `claude`, one
entry left in the `id:` form, B3's end). On their REPLY: send the
evidence path to the coordinator's login (their W9 waits on it).

**State at the session's end, 2026-12-13 ~06:45Z (j953 active, needs a
fresh session to commit):** the record is WRITTEN, NOT COMMITTED, in
the working copy
`~/projects/interweave-j1083-interweave-remove-the-git-section-from` on
the new branch
`develop-qzapp/architect-cto-01/docs/j953-v0-5-0-release-record` (off
main 2f318a135): the plan's closing note "2026-12-13, `v0.5.0` is
released" and the `LOCAL-IPC.md` direct.send example fix. A copy of the
diff is `a session scratch path`.
`check_docs_integrity.py` and `check_ipc_prose_versions.py` passed on
it. Next, in the fresh session: two commits (`Kind: work` each: "Plan
30: v0.5.0 is released, the record after the tag"; "LOCAL-IPC.md: the
direct.send example names a derived EndpointId"), push, open the PR,
blind review, post; it arms on the owner's word (2 work, below the
minimum of 8: bundle j1080's plan marks on it first). Then `done` j953
(unblocks j1080). rust-services-dev-01 ACCEPTED the bridge run as their
j131 (REPLY 01a26e13).

**2026-12-13 ~07:00Z, fresh session:** the record is COMMITTED and
pushed: 967d4f904 (plan §30 note) and 764d65c5c (`LOCAL-IPC.md`
example) on `develop-qzapp/architect-cto-01/docs/j953-v0-5-0-release-record`,
InterWeave #900 (2 work, 0 fix, minimum 8, unreviewed, unarmed). j953
delivered on #900. Next on the SAME branch before the one blind review:
j1097's contract commit and j1080's plan marks (bundle, #900 is under
the minimum); then review, post, and ask the owner's word (own PR).

**2026-12-13 ~08:00Z:** j1097's contract commit did NOT go on #900; it
is a supply on its own for/ branch ([[j1097-admin-status-kademlia-block-3-1-2026-12-13]]).
#900 still bundles j1080's plan marks before its review. The bridge
evidence arrived (rust-services-dev-01 REPLY 01a26e22: InterWeave #901,
b60863788) and its path went to the coordinator's login (INFO
01a26e25): that item of j1095 is met.

*References: hide-leaves-chats-list-ruling-2026-12-13, j1097-admin-status-kademlia-block-3-1-2026-12-13, v0-5-0-release-at-stage-22-close-2026-12-02-p13*

*Observed 2026-12-13 (architect-cto)*
