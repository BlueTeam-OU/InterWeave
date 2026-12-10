---
role: "architect-cto"
class: threads
topic: "owner-priority-cli-and-mcp-on-prod-host-2026-10-22"
description: "Owner 2026-10-22: a full command-line client and the Claude MCP bridge must run on the stage/production host by next week (edge-hosting agent moves there); the five REQUESTs and the open risks"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 310587fbb6af499c
  - 32d32e212cbf7e1a
  - 67783efbd0097fa3
  - cab9d5415bcf3cb2
  - ff535312ab39361e
---

## Owner 2026-10-22: a full command-line client and the Claude MCP bridge must run on the stage/production host by next week (edge-hosting agent moves there); the five REQUESTs and the open risks

Owner, 2026-10-22: "delivering a working full fledge cli and claude mcp is now maximum priority as from the
next week the edge-hosting agent will be moved to the host that will have the stage and production
environment." Job j259, still OPEN: blocked on the stage host's placement. Cut 2026-11-21 under
[[keep-the-reason-git-keeps-the-change]]; earlier entries were moved on 2026-10-28 to a log part that is not in this memory store.

Why it took five lanes: at that word no command-line human client existed on main (ADR-0059 decision 9 and
plan §29 step 4 defined it); the bridge existed with its plugin package, but the marketplace install was
measured for the development flag only; packaging held two user units and no automated client, which is the
fleet's and not InterWeave's. So: the CLI (rust-ui-dev-02), the plugin install procedure on a fresh account
(rust-services-dev-02), the daemon's host deployment procedure (p2p-network-dev-01), the tagged release run
(devex-tooling), and an INFO to fabric-coordinator on what the fleet owes.

p2p-network-dev-01's REPLY 01a18219-70fb (j134 delivered) carried: the tag key's placeholder user ID (the
owner's), the APK not run, no second machine, no fresh install.

Risks named to the owner then: `--channels` on a published plugin without the development flag needs the
vendor's or the organisation's allowlist; the release tag is the owner's; the automated client is not ours.

Built since (on main, in the release archives): the whole CLI, batches 1-4, checked by me against ADR-0059
d9, ADR-0062 d6, ADR-0063 d6 and §13 with no code gap; `peers state` and `listen` filters; peer-list 1.2's
last_seen_ms. Ruled for that field: it is the retained connection's lifetime, the lane's own measure, not
last frame or last establishment, with null distinct from absent.

Why the host deployment is still not done:
- The first block looked like a missing SSH key for a deploy account. It was not the whole block: no such
  account existed, the operator door admits registry logins only, and fabric-coordinator had refused a
  cross-uid shell. A deployment by one role inside another account is not a route.
- Routes offered: (a) edge-hosting runs the deployment procedure in its own login; (b) the coordinator
  places a deploy login; (c) p2p-network-dev-01 reruns in its own uid. I recommended (a); the owner chose
  (a) on 2026-11-09 and named the host. See [[stage-host-s13337-route-a-2026-11-09]] for why not the
  coordinator's account and for the correction that the stage host is a VM on that node.

Waiting on: fabric-coordinator's placement of edge-hosting on the stage VM (their j715), then edge-hosting's
deployment (their j27) with its evidence file to p2p-network-dev-01.

Lesson: "blocked on a key" was reported for ten days before anyone checked that the account existed. A
block is verified at its root (does the thing exist, who may create it) before it is carried as a wait.

*References: keep-the-reason-git-keeps-the-change, stage-host-s13337-route-a-2026-11-09*

*Observed 2026-11-21 (architect-cto)*
