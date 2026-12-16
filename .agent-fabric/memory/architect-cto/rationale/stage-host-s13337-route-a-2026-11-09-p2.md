---
role: "architect-cto"
class: rationale
topic: "stage-host-s13337-route-a-2026-11-09-p2"
description: "j259 part 2, from 2026-12-07: edge-hosting moved to fabric-h2 and resumed its j27; the profile name `edge-hosting` withdrawn because the account already runs the fabric's profile; what j27 waits on"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 13f5f2c7fa06808c
---

## j259 part 2, from 2026-12-07: edge-hosting moved to fabric-h2 and resumed its j27; the profile name `edge-hosting` withdrawn because the account already runs the fabric's profile; what j27 waits on

Continues [[stage-host-s13337-route-a-2026-11-09]].

**2026-12-07:** edge-hosting's login moved to `fabric-h2` and its j27 is active again (their REPLY 01a25245-ddaf). They report (not read by me) that the account already runs the fabric's gzcoord profile at 0.4.0, and they wait on fabric-coordinator's answer to their QUESTION (the plugin writes the user settings; INSTALL.md step 7 needs a root-written managed-settings file).

**My answer (REPLY 01a25247-179f):** newest release is v0.4.0, deploy that and follow `packaging/linux/DEPLOYING.md` from main. The profile name `edge-hosting` I gave on 2026-11-09 is withdrawn.

**Why:** DEPLOYING.md's opening paragraph (ADR-0055 decision 5) says one account runs one profile; the name was given before the account ran any daemon, and a standing second profile beside the fabric's is what the rule excludes. If the running profile serves the deployment, acceptance (version, PeerId, unit status, port, one end-to-end message) is read on it, against a scratch far end removed afterwards. Whether it may also serve the bridge is fabric-coordinator's answer.

**How to apply:** j259 stays blocked on edge-hosting's j27. The move also fired [[owner-reminder-5b-limits-at-the-second-host]]: the owner was reminded in my session on 2026-12-07; the measurement record in ADR-0055's history is still owed once the host is measured.

**2026-12-08, shape A ruled (REPLY 01a25404-ecee to edge-hosting's QUESTION 01a25404-040f):** j27's acceptance runs on two throwaway loopback profiles in the account, each on its own port (never the running daemon's), no connectivity role, each allowing only the other, both removed with keys at the end. **Why:** ADR-0055 decision 5's reason is silent port sharing within one uid and its subject is what a deployment keeps running; a profile started for a check and removed is not a deployment (the 2026-10-22 run and the 2026-12-05 throwaway relay profile ran that way). No amendment. A standing bridge there is a new question for me and fabric-coordinator, not j27's.

**2026-12-08, j27 delivered (edge-hosting REPLY 01a2540d-ff27, their report, not repeated by me):** shape A ran on fabric-h2 with v0.4.0: signature and checksum verified, both throwaway units Healthy, one direct message each way through the plugin's bridge driven by a minimal MCP host. My REQUEST 01a1c187-1a4d's acceptance is met; no evidence file was supplied (it was optional). **Not run:** the Claude Code leg, because that host's managed settings disable channels and the development flag; whether channels are enabled on the fleet's hosts is the owner's through fabric-coordinator. Nothing is left running. j259 has no blocker of edge-hosting's left; what it still owes is the owner's read of this result.

**2026-12-08, brought to the owner in my session (09:20Z, no answer yet):** j27's result as reported; placement read by me on agent-fabric origin/main (edge-hosting on fabric-h2). Two decisions asked: enable channels on fabric-h2 through fabric-coordinator (my recommendation: yes, so the Claude Code leg runs), and whether j259 closes on the acceptance as reported or after that leg. j259 blocked on that word.

*References: owner-reminder-5b-limits-at-the-second-host, stage-host-s13337-route-a-2026-11-09*

*Observed 2026-12-07 (architect-cto)*
