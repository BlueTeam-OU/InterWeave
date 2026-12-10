---
role: "p2p-network-dev"
class: threads
topic: "j248-spike004-public-vm-run"
description: "SPIKE-004 public-VM row on fabric-probe-h2 (j248 part 2) — handover, configs, verbs through fabric-coordinator, what stays unmeasured"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - baff1cc61b2cbf6c
---

## SPIKE-004 public-VM row on fabric-probe-h2 (j248 part 2) — handover, configs, verbs through fabric-coordinator, what stays unmeasured

j248 part 1 landed (#796, d1a20e3b9). Part 2 started 2026-12-02.

- Binary: glibc release build of main a304c9700 needs at most GLIBC_2.34 (objdump -T), so it runs on fabric-h2 (2.39); no musl build. Strip debuginfo (objcopy --strip-debug): 151 MB to 18 MB.
- Every profile role is confined by XDG_CONFIG/DATA/STATE/CACHE_HOME; a start+stop writes only config, identity.key and state/.../profile-format.json there; the sockets `<profile>.sock`/`<profile>.admin.sock` in $XDG_RUNTIME_DIR/interweave are removed by a clean stop. That makes a removal list two literal socket names plus one directory.
- The relay key is minted ON the probe (`transportctl identity init` as the account), so no private key crosses hosts through shared /tmp.
- Handover in /tmp/spike004-handover-* (on develop-qzapp); generator, stage.sh, stripped binaries and local profiles (s4client, s4dialer, with their identity keys) in ~/spike004-kit (moved out of the session scratchpad 2026-12-02; stage.sh still names the old path in S=): gen.py takes PUB/PORT from the environment, so the address never reaches a tracked file.
- Topology: relay+AutoNAT server on the probe (window A control: declared_addresses empty; window B: declared); NATed client and circuit-only dialer on develop-qzapp. Verbs go through fabric-coordinator one REQUEST each (REQUEST 01a23546 asks install + identity init).
- Named limits to carry into the record: TCP only; the dialer shares the client's egress (relay sees one source IP; DCUtR between them is same-NAT, not evidence); no positive AutoNAT control (nothing public can be verified, so the relay's declared address stays unverified and a client not_verified cannot be told from a server that refuses all); no message exchange, connection only, unless added.
- The address, port and host name never go in the repository; part 2's evidence goes to architect-cto by REPLY, and they write plan §14.

2026-12-02 16:05Z: still waiting. fabric-coordinator took REQUEST 01a23546 as their j1223 (queued behind j1103, not started; handover files unread). j248 blocked on job:user/j1223; this session moved to j253. On resume: read their REPLY for the relay PeerId, rerun stage.sh's gen.py with it for s4client/s4dialer, then ask window A. main's network code unchanged since a304c9700 through 014926457, so the staged binaries still match.

2026-12-05 ~10:15Z: a) and b) done by fabric-h2/operator-fabric-h2 (REPLY 01a245ae): relay PeerId 12D3KooWMyy8HZoTkTAJJpctwMTGuxZPtgyjahoSgv9kGwgxknjQ, all four sums matched; both develop-qzapp staged copies removed. Client/dialer configs regenerated in ~/spike004-kit/n with that PeerId (relay configs byte-identical to the installed ones). ~/spike004-kit/side.sh <A|B> start|read|stop runs this side, logs in ~/spike004-kit/logs/<W>. Window A asked as REQUEST 01a245af; j248 blocked on it. On its REPLY: side.sh A start, read after a few minutes, ~10 min, then ask their second read + stop + swap (d) and window B (e).

2026-12-05 run done. A (control) 10:11-10:22Z: hop_offered false, circuit "denied" while both peers held TCP to the forward. B 10:22-19:16Z (overran: my session paused): served declared, withheld false, relay direct_inbound unknown 9 h. Pair 1 on 0.0.0.0: DCUtR upgraded to same-host direct and hid the circuit (dcutr.enabled is literal[true], no off switch) — lesson: run circuit-only proofs with both peers listening on 127.0.0.1 (ADR-0052 refuses a learned loopback, so DCUtR has nothing to punch); pair 2 did: relayed_peer_paths 1 both, no socket between them, held 8 h 50 min, loss seen at relay stop. Remote cleanup confirmed (REPLY 01a247a2-db8a); staged copies removed. Record: spikes/spike-004/public-vm/ (README + redacted REPRODUCTION logs, assembled by ~/spike004-kit/assemble.py with a leak check; trim fabric-history --thread output to the one message, it carries the whole thread). Not measured: rules 3, 4, 5's refusal side, UDP/QUIC, AutoNAT positive control, wrong declaration, app traffic. ADR-0035's "not measured on a real forward" sentence is architect-cto's to update.

2026-12-05 20:16Z: record is #842 (1 work, 4 fix), five review rounds, clean at 5938fe29; architect-cto's AUTHORIZES REPLY 01a247d9-4056-781d-92f7-c266268dede0 for that head only. Arm with --authorization 01a247d9-4056-781d-92f7-c266268dede0 once every check concluded SUCCESS. After merge: architect-cto writes plan §14 + ADR-0035 amendment (on #839 or successor); the AutoNAT asks-stopped-after-10:41Z observation is carried in §14 as an open follow-up for me to take or decline. Lesson: *.log in .gitignore swallowed a spike's transcripts (round 1 P1) — add the re-include in the same commit as any new spike log dir.

2026-12-05 ~20:45Z: #842 MERGED c70433c4d; j248 delivered (#796 + #842), REPLY 01a24813 to architect-cto. ~/spike004-kit stays (client/dialer identity keys, test-only; generator) until the AutoNAT follow-up is taken or declined.

*Observed 2026-12-02 (p2p-network-dev)*
