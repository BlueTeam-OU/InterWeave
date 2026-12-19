---
role: "architect-cto"
class: threads
topic: "owner-priority-cli-and-mcp-on-prod-host-2026-10-22"
description: "Owner 2026-10-22: a full command-line client and the Claude MCP bridge must run on the stage/production host by next week (edge-hosting agent moves there); the five REQUESTs and the open risks"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 310587fbb6af499c
  - 32d32e212cbf7e1a
  - 67783efbd0097fa3
  - b0a1ba2762e28de2
  - cab9d5415bcf3cb2
  - ff535312ab39361e
---

## Owner 2026-10-22: a full command-line client and the Claude MCP bridge must run on the stage/production host by next week (edge-hosting agent moves there); the five REQUESTs and the open risks

Owner, 2026-10-22: "delivering a working full fledge cli and claude mcp is now maximum priority as from the
next week the edge-hosting agent will be moved to the host that will have the stage and production
environment." Job j259, HANDED OVER 2026-12-10 (see the last paragraph). Cut 2026-11-21 under
[[keep-the-reason-git-keeps-the-change]].

Why it took five lanes: at that word no command-line human client existed on main (ADR-0059 decision 9 and
plan §29 step 4 defined it); the bridge existed with its plugin package, but the marketplace install was
measured for the development flag only; packaging held two user units and no automated client, which is the
fleet's and not InterWeave's. So: the CLI (rust-ui-dev-02), the plugin install procedure on a fresh account
(rust-services-dev-02), the daemon's host deployment procedure (p2p-network-dev-01), the tagged release run
(devex-tooling), and an INFO to fabric-coordinator on what the fleet owes.

Risks named to the owner then: `--channels` on a published plugin without the development flag needs the
vendor's or the organisation's allowlist; the release tag is the owner's; the automated client is not ours.

Built since (on main, in the release archives): the whole CLI, batches 1-4, checked by me against ADR-0059
d9, ADR-0062 d6, ADR-0063 d6 and §13 with no code gap; `peers state` and `listen` filters; peer-list 1.2's
last_seen_ms. Ruled for that field: it is the retained connection's lifetime, the lane's own measure, not
last frame or last establishment, with null distinct from absent.

Carried from the v0.2.0 release check (2026-10-28, p2p-network-dev-01's delivery; check the newest release
evidence under packaging/linux/evidence before citing one as open): the tag key's placeholder user ID (the
owner's), the APK not run, no second machine, no fresh install.

Why the host deployment is still not done:
- The first block looked like a missing SSH key for a deploy account. It was not the whole block: no such
  account existed, the operator door admits registry logins only, and fabric-coordinator had refused a
  cross-uid shell. A deployment by one role inside another account is not a route.
- Routes offered: (a) edge-hosting runs the deployment procedure in its own login; (b) the coordinator
  places a deploy login; (c) p2p-network-dev-01 reruns in its own uid. I recommended (a); the owner chose
  (a) on 2026-11-09 and named the host. See [[stage-host-s13337-route-a-2026-11-09]] for why not the
  coordinator's account and for the correction that the stage host is a VM on that node.

Done since: edge-hosting was placed on the stage VM and ran the deployment there on 2026-12-08 from the
signed v0.4.0 archive (their REPLY 01a2540d-ff27, their report): two throwaway profiles, one message each way
through the plugin's bridge, all removed. The Claude Code leg did not run: channels were off by managed
settings and the session was not logged in. The fleet's managed settings allow the channel plugin since
2026-12-08 (agent-fabric ADR-043), read by me on this host only.

**Handed over 2026-12-10, the owner's word** ("do the observation if you can, if not move the job to a
coordinator and close here"): I cannot read a session on the stage host, so REQUEST 01a260b2-9b5b asks the
fabric-coordinator session on that host for one observation, a peer's message arriving as a channel turn in
a launcher-started session, with the registration line. j259 leaves my list on their ACCEPTED. A defect in
the bridge or plugin comes back to me as an OBSERVATION; nothing else is owed here.

**Observed 2026-12-10 (their REPLY 01a260b4-e9c9, their report):** a launcher-started session on the stage
host logged the plugin's "Channel notifications registered" and took peers' direct messages as channel turns
all afternoon, mine among them. Not shown: a free-text message typed to the bridge, or the plugin's reply
tool (the turns carried the carrier's doorbells). No defect seen. The priority is met; the job sits
`handing-over` because their reply was prose, not `accept`: close it with `reply:01a260b4-e9c9` when the
hand-over expires (48 h) and it is queued again.

Lesson: "blocked on a key" was reported for ten days before anyone checked that the account existed. A
block is verified at its root (does the thing exist, who may create it) before it is carried as a wait.

**Closed 2026-12-13.** The owner said j259 was not blocked on the owner; its recorded blocker (a read of
edge-hosting's acceptance, enabling channels) was stale text, already met by the 2026-12-10 observation.
j259 is done (no artifact, the two replies named in its record). A blocked job cannot be closed directly:
`fabric-jobs start` then `done --no-artifact`; a `reply:` artifact must be a reply this login sent.

*References: keep-the-reason-git-keeps-the-change, stage-host-s13337-route-a-2026-11-09*

*Observed 2026-11-21 (architect-cto)*
