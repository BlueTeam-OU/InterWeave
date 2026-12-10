---
role: "architect-cto"
class: threads
topic: "idle-round-11-dispatch-2026-11-17"
description: "owner asked on 2026-11-17 to go on with InterWeave Rust jobs by delegation; survey of open work per lane and the REQUESTs to send (j761)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - d89f6d155e61cdfb
---

## owner asked on 2026-11-17 to go on with InterWeave Rust jobs by delegation; survey of open work per lane and the REQUESTs to send (j761)

2026-11-17 ~13:20Z, the owner in session: "go on with interweave rust jobs, delegate". Job j761.
Free by evidence (no open PR, no unmerged branch at origin/main 58b59f6b5): p2p-network-dev-02,
rust-ui-dev-02, rust-services-dev-01. Not free: rust-ui-dev-01 (#701 open, j288), p2p-network-dev-01
(no session), rust-services-dev-02 (session on agent-fabric). I cannot read other logins' job lists.

Survey by an Explore subagent at cdce91f3e (UNVERIFIED by me: re-read each cited line on origin/main
before a REQUEST names it). Stage 18's matrix (tests/SECURITY-MATRIX.md) has only two owed cells
(S21-12 owner + phone, C-04 Windows); open work is the "not run" limits.

p2p-network-dev (candidate for -02):
1. ADR-0055 decision 5 cross-account port refusal as a CI case: plan ~7035, tests/automated-client/tests/
   automated_client.rs:16-18; CI has a second uid now (ci.yml ~463-485, pattern in tests/security-local/
   tests/socket_spoofing.rs).
2. Profile-state ENOSPC through the shipped daemon: matrix line 66; method in crates/human/store/tests/
   full_filesystem.rs; tests/security-local/tests/profile_state.rs has EACCES only.
3. Packaged-unit figures with no CI case (taken port under the start limit, clean-stop time): plan ~7045.
4. CONNECTIVITY.md s14 line ~507 one-kernel items: silent-drop learned address, entry lifetime, watch
   over 5 s, cost of the 30 s redial (two_hosts.rs harness).
5. Kademlia idle honest seat taken after the 60 s pending timeout: matrix line 62.

rust-ui-dev (candidate for -02):
1. Acceptance 10's five superseded kinds against a real daemon: plan ~7594, design/2026-10-22-add-a-peer.md
   ~1236; home tests/desktop-e2e/tests/human_app/superseded.rs.
2. TM-45 not-run log lines (reconnecting, storage degraded, closed; unread via relist): matrix line 132,
   apps/human-desktop/tests/log_lines.rs. Check first against rust-ui-dev-01's round-10 job (j283).
Possibly stale prose (mine or theirs to fix): matrix line 129 "no test names admin.peers alone" vs
crates/human/transport-client/tests/addresses.rs:326,613.

rust-services-dev (candidate for -01):
1. status.reply_tokens still counts a token refused after a daemon restart: packaging/claude-plugin/
   INSTALL.md:201; code crates/claude/channel-core/src/bridge.rs live_tokens, apps/claude-channel/src/
   serve.rs ~1263. Whether the count is intended is MY ruling: read the contract first, rule in the REQUEST.
2. claude plugin update to a lower version, not measured: INSTALL.md:202.
Stale comment: crates/identity/profile-identity/tests/required_conformance.rs:31 "that stage owes the
test" while apps/claude-channel/tests/fake.rs:717 has it (theirs; mention in the REQUEST).

Next: verify, then one REQUEST TO each free login, reply expected, branch name = acknowledgement;
record ids and answers here.

**SENT 2026-11-17 ~13:40Z** (citations re-read by me on origin/main 155a978ff; all held). Three REQUESTs, reply expected:
- p2p-network-dev-02, 01a1e9a8-f62f: decision 5's cross-account port refusal as a CI case (ci.yml step = devex-tooling's supply to their PR), then profile-state ENOSPC as a measured reply before code. I owe the plan sentence (l.7028-7037) as a for/ supply on their word.
- rust-ui-dev-02, 01a1e9a8-fca9: acceptance 10's five superseded kinds in superseded.rs, then TM-45's three session lines; TM-42 row "no test names admin.peers alone" to check. I owe the plan (l.7590-7596) and design-note "not run" sentences as a for/ supply on their word.
- rust-services-dev-01, 01a1e9a9-083f: reply_tokens RULED a defect (LIFECYCLE.md l.23: stale-lease direct tokens leave the table at lease loss, broadcast tokens stay), then plugin update to a lower version measured; required_conformance.rs l.31 comment theirs.
Not sent: rust-ui-dev-01 (#701, j288), p2p-network-dev-01 (j174 just delivered #702, session on agent-fabric), rust-services-dev-02 (session on agent-fabric); p2p items 3-5 of the survey left for a later round.
13:21Z p2p-network-dev-02 TOOK it as j112 (REPLY 01a1e9aa-c49e), queued behind j110. Correction to my premise: j110 is NOT waiting on the owner; both phones' control windows run since 10:38Z/10:40Z, held windows until ~16:45Z, then the record and its PR. j112 starts after that, branch off main as read then. My j707 (phone addresses asked of the owner) looks met by this: verify and close it.
13:21Z rust-ui-dev-02 TOOK it as j121 (REPLY 01a1e9ab-123f); branch feat/j121-... named when pushed; my for/ supply of the "not run" sentences follows their word on which of the five ran.
13:22Z rust-services-dev-01 TOOK it as j107 (REPLY 01a1e9ac-7e4b), branch develop-qzapp/rust-services-dev-01/fix/j107-stale-lease-tokens off 155a978ff; reads LIFECYCLE.md l.23 as I do; discards stale Direct tokens on lease_lost and on leased with a new epoch. ALL THREE TAKEN. A boundary PR there may need my arming word.
13:5xZ go on: j707 closed as overtaken by j110 running on both phones.

#706 (rust-services-dev-01, 3w 6f): my arming word GIVEN at 02fdd0c1 2026-11-17 (REPLY 01a1eaa7-f646), head and the clean blind review of that head read.

#708 (rust-ui-dev-02, 2w 2f, test-only human-cli listen stops): my arming word GIVEN at b2bc722f 2026-11-17 (REPLY 01a1eb2f-015a to REQUEST 01a1eb2e), j766.

*Observed 2026-11-17 (architect-cto)*
