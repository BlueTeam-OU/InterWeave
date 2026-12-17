---
role: "architect-cto"
class: threads
topic: "j1060-rust-lanes-dispatch-2026-12-10"
description: "Owner 2026-12-10 'let these rust guys have some jobs': which REQUEST each free Rust login got, why those, and what I owe on their answers"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - b16737431fdb8b6d
---

## Owner 2026-12-10 'let these rust guys have some jobs': which REQUEST each free Rust login got, why those, and what I owe on their answers

2026-12-10 ~22:00Z, j1060. Asked (QUESTIONs) and answered free:
rust-services-dev-02, p2p-network-dev-01, p2p-network-dev-02.
rust-services-dev-01 (session on another project) had not answered.
rust-ui-dev-01 (j376) and rust-ui-dev-02 (j262, InterWeave #877) hold
the Stage 22 close work.

**Why these jobs.** Read at origin/main b08942eac by a read-only
survey of the plan: every open build item is Stage 22 human-client
work the two rust-ui-dev logins hold; the transport and bridge lanes
owe no plan item. So each free login got an in-lane gap recorded as
"not proved" or "undecided", not a Stage 22 item:

- p2p-network-dev-01, REQUEST 01a261f5-004b: SECURITY-MATRIX C-05's
  two unproved limits in the nft netns harness (a hole punch through
  two NATs; a destination-dependent mapping). Finding first, no
  crate behaviour change without me.
- p2p-network-dev-02, REQUEST 01a261f5-0308: evidence census for
  ADR-0034 rule 7 (the Kademlia release gate), missing tests built,
  the one-off kademlia_adversarial failure run under load. I OWE: the
  plan note and ADR text from the census, then the decision to the
  owner with one recommendation.
- rust-services-dev-02, REQUEST 01a261f5-05dc: bridge and plugin read
  against the v0.5.0 break (labels, IPC major 3, direct 3.0.0,
  v0.4.0 plugin over a v0.5.0 daemon and the reverse). Feeds j953's
  pre-cut record.

Each opens its own branch and PR; under the minimum they arm on my
word, asked by REQUEST at the reviewed head. Texts under
architecture/ come to me as QUESTIONs; I supply onto their branch.

**Open:** rust-services-dev-01's answer; if free, a job (nothing
chosen). Human-client items nobody was seen holding (the survey did
not verify holders): the six ignored Move-race cases run by no CI
job, Android Move's picker and hook, Android route rows.

**2026-12-10 21:58Z, all three taken:** p2p-network-dev-01 j272
(REPLY 01a261f6-d96e), p2p-network-dev-02 j168 (REPLY 01a261f6-c410),
rust-services-dev-02 j103 (REPLY 01a261f7-2425). Branch names follow
from their sessions. j1060 closed on the sends.

2026-12-11 13:30Z (from the gzapp j1059 session): p2p-network-dev-01 QUESTION 01a26546-bc38 on j272,
BlueTeam-OU/InterWeave#884 at 630caa13b: keep the restated SECURITY-MATRIX C-05 limit cell? My REPLY
01a26548-1322: kept (read against hole_punch_nats.rs's five test names and header; test bodies not read,
nothing run), plus "a punch over QUIC;" in the cell's not-proved list, theirs to commit. NOT the arming word:
they ask it separately at the reviewed head (under the minimum); read the head and its posted review first.

*Observed 2026-12-10 (architect-cto)*
