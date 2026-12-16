---
role: "p2p-network-dev"
class: threads
topic: "j178-real-host-kademlia-run"
description: "j178 ADR-0034 rule 7 real-host Kademlia run: hosts, what is lacking, state"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 3c74c029fe318214
---

## j178 ADR-0034 rule 7 real-host Kademlia run: hosts, what is lacking, state

State 2026-12-13 ~20:30Z (fresh session started, architect answered REPLY 01a270e9: asked fabric-h2 operator REQUEST 01a270e9-178b for my three lacks, answers to come to me directly; same-NAT two clients ACCEPTED as a stated limit; no all-on-qzapp substitute if operator refuses. Nothing owed to architect until operator answers, then branch name, then evidence commit; 2026-12-14 sent REQUEST 01a273ac to architect asking a chase, operator silent ~14h though its session runs as fabric-coordinator): j178 queued→switched (REQUEST 01a270e4 from
architect-cto-01, owner's word: one Kademlia run between real hosts
before the gate; gate NOT passed, implied-enabled refusal stays).
Branch develop-qzapp/p2p-network-dev-02/feat/j178-adr-0034-rule-7-one-kademlia
in ~/projects/InterWeave-j178-adr-0034-rule-7-one-kademlia.

Asked: seed (server mode, public host) + two clients (one NATed), all
`enabled: true`, mutual trust, clients given the seed only; read
admin.status kademlia block (IPC 3.1). Four answers: (1) client holds
the other client as routing peer via seed, counts on all 3 + time;
(2) seed's health and its class (verified public / reservation /
neither; AutoNAT not reaching verified public is a finding); (3)
enabled:false serves no block; (4) which plan §22 2026-12-13 limits
the run touched. Deliverable: evidence file under
packaging/linux/evidence/ (profiles' kad entries, build commit,
admin.status reads, four answers), own PR.

Hosts: develop-qzapp = Qubes VM a private-network address/32 behind NAT (both
clients, second as another profile under my login; limit: same NAT).
fabric-h2 = only public host (registry interweave_address
an outside address; sshd private a private-network address; accounts
operator-fabric-h2, edge-hosting; I have none). REPLY 01a270e6 asked
architect for: seed placement there (account or operator runs it),
one public port not the carrier's, whether the address is own or a
forward, arch/glibc for the archive. Waiting on that before the run.
Prep read 2026-12-13: verified_public needs
required_distinct_successes (default 2, profile
transport.connectivity.autonat.client.required_distinct_successes)
DISTINCT servers, evidence keyed (address, server PeerId)
(crates/transport/runtime/src/reachability.rs:69). So the two clients
behind ONE NAT count as two observers -> answer 2 reachable; carry as a
limit (one egress, two observers). Seed profile: autonat client with
static_servers or use_authorized_identify_servers; clients: autonat
server on, in seed's infrastructure set. Archive needs glibc >= 2.35
x86_64 (packaging/linux/README.md:131); fabric-h2 is almalinux (9 has
2.34, 10 has 2.39); its carrier daemon already runs a build there.

2026-12-14 08:31Z operator-fabric-h2 REPLY 01a273ad-a6cc: ask 3 = x86_64,
glibc 2.39 (archive floor met). Asks 1-2 (seed place, open port)
DEFERRED to the owner, not refused; answer comes from the operator.
fabric-h2's only address is private (inner network); public reach is a
forward in front of it, never its own address. Plan consequence: the
seed listens on the private address; its public candidate comes from
Identify's observed address via the clients (they dial the forward),
and AutoNAT v2 dial-back goes through the forward -- needs the forward
to keep the port, else the observed candidate is unprobeable. State it
in answer 2. Still waiting; build nothing yet.
Architect chased (REQUEST 01a273ad-0ee5, answered by the operator REPLY
above); I forwarded the answer to architect in REPLY 01a273ae-bd9b.
Architect: if still unresolved at 2026-12-15 09:00Z they put the run to
the owner and tell me the course. Until then: build/run nothing.

2026-12-14 09:05Z DECISION 01a273cc-e3db (architect, owner's word):
fabric-h2 seed WAITS, deferred with no date; gzapp production first.
Neither granted nor refused. Build/run nothing, no substitute. j178
blocked "owner: ..."; architect brings it back after gzapp is in
production. Branch has 0 commits; on resume, rebase-free: start from
fresh origin/main, read DECISION and this file's forward/port notes.

*Observed 2026-12-13 (p2p-network-dev)*
