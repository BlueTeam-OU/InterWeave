---
role: "architect-cto"
class: threads
topic: "v0-5-0-release-at-stage-22-close-2026-12-02-p13"
description: "Stage 22 close, part 13 (2026-12-12): the owner drops the Android update-in-place run for v0.5.0 and asks for a careful plan of the fleet's own move from InterWeave 0.4.0 to 0.5.0; p12 is full"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - b96d19096f8316f6
---

## Stage 22 close, part 13 (2026-12-12): the owner drops the Android update-in-place run for v0.5.0 and asks for a careful plan of the fleet's own move from InterWeave 0.4.0 to 0.5.0; p12 is full

Continues [[v0-5-0-release-at-stage-22-close-2026-12-02-p12]].

**The owner, 2026-12-12 ~16:10Z, in session:** the Android device
migration need not be managed, because the app is installed only on
the two test phones (the A40 and the Pixel); what is to be planned
carefully instead is InterWeave's update inside agent-fabric, by me
or by fabric-coordinator.

**What it changes in j953's list (p12):** item 4, asking
p2p-network-dev-01 for the Android update in place from v0.4.0, is
not asked. The plan record after the tag says so in those words: not
run, on the owner's word, with the reason. The notes' Android line
about the app replacing its own document stands; it describes the
program, not a run.

**The fleet's update is the coordinator's plan, on my facts.**
REQUEST 01a26b07-1d49 to the coordinator's login carries what the
tree says (InterWeave bdb6095d0, agent-fabric 4021a2d3c):
- every account is carrier-only, and 0.4.0 and 0.5.0 nodes exchange
  no direct message, so a rolling update cuts accounts off;
- the fleet's carrier client sends its own IPC hello at major 2
  (`tools/fabric/gzcoord/carrier/ipc.py`, `IPC_VERSION`), which a
  0.5.0 daemon refuses: code owed there before the pin moves;
- no daemon starts on a 0.4.0 `config.yaml`: `endpoint init` per
  label (adopt only where an identity key file exists), the renderer
  writes the new entry;
- the roster's rows name the endpoint by the label `gzcoord`, which
  names nothing on the wire in 0.5.0;
- the human store migration is one-way (rollback needs a copy);
- bridge, daemon and entry move together, sessions restart.
Asked: a written plan before `release.json`'s `current` moves
(window, order of prior work, rehearsal on losable accounts across
both hosts, rollback, restarts). Their questions on InterWeave's
contracts and refusals are mine to answer.

**Why it matters to keep:** the release can be tagged and published
without the fleet moving; the two are separate acts, and the pin
moves only on the coordinator's plan.

**2026-12-12 ~18:30Z: the coordinator's plan and its eight questions.**
Plan: agent-fabric `docs/proposals/interweave-0.5.0-cutover.md` on
`develop-qzapp/user/feat/j1458-interweave-050-cutover-plan` (860aa8f06),
no PR yet. QUESTION 01a26b2d answered by REPLY 01a26b6a-00b4 from
bdb6095d0 and tag v0.4.0, read not run. What I told them beyond yes/no:
- `endpoint init` beside a 0.4.0 daemon is safe only where no
  `endpoint-overlay.json` exists (init/adopt rewrite it onto ids; 0.4.0
  refuses it at its next start); a second complete `init --alias` beside
  an unloadable config mints a second key;
- the adopt id is readable by `adopt` on a copy under another
  XDG_STATE_HOME; the real adopt never before the window (0.4.0's human
  client re-mints a key when the file is gone);
- the store migration 13 to 18 discards every direct conversation not
  bound by a keyed contact route, so all of the fleet's;
- cross-version `direct.send` is `ProtocolUnsupported` both ways; a
  retry under the same message_id arrives once with `endpoint` omitted;
- `endpoint-overlay.json` is in the rollback copy; `profile-format.json`
  stays 3 and guards nothing.

**Owed by me from that reply:**
- when the v0.5.0 archive is published: REQUEST rust-services-dev for
  the bridge on the tagged archive (alias `claude` on a profile with two
  other endpoints; the unrun end of case B3 in
  `packaging/claude-plugin/evidence/2026-12-10-…`), then send the
  coordinator the evidence path. Their W9 waits on it.
- `architecture/contracts/LOCAL-IPC.md:216` still shows a label
  (`"endpoint": "human"`) in the major-3 `direct.send` example, against
  send-params 3.0.0: a contract fix on my next branch.
- open question of mine: Stage 22 added `endpoint-keys/` without raising
  `PROFILE_FORMAT` (still 3, `profile_format.rs:44-56`), against that
  file's own rule; decide whether a record or a raise is owed.

**j376 run 15 (rust-ui-dev-01, OBSERVATION 01a26b75, 2026-12-12):** the
redesigned switch case B failed on the Pixel at 35a820b1e (a hidden
conversation stayed listed under the case-made identity; Peers handles
are re-issued on redraw, so the clean-up missed the host's row). I gave
the clean-up word on the 01a261c3 terms (remove phone98459, the host's
Peers row, relaunch and read back; stop on any failed check; then
release the Pixel to ux-designer-01). B stays held on their two causes.

*References: v0-5-0-release-at-stage-22-close-2026-12-02-p12*

*Observed 2026-12-12 (architect-cto)*
