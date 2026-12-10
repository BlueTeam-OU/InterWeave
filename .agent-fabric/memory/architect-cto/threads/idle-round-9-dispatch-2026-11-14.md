---
role: "architect-cto"
class: threads
topic: "idle-round-9-dispatch-2026-11-14"
description: "owner asked for InterWeave work for the idle p2p-network-dev logins; two REQUESTs from the hold rule's Not-proved list; #667 armed"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 284d2c9d8ffb1696
  - 46f6613afba369c0
---

## owner asked for InterWeave work for the idle p2p-network-dev logins; two REQUESTs from the hold rule's Not-proved list; #667 armed

2026-11-14, the owner in session: the network developers are idle, give them
InterWeave work. Both had every branch on main and no open PR. Two REQUESTs,
reply expected, from the "Not proved, by name" list of CONNECTIVITY.md s14
(A 2026-11-13):
- p2p-network-dev-01, 01a1da16-2f97: the same-connection choice over two real
  Swarms (crossing real dials) and an outage past several dial-backoff steps.
- p2p-network-dev-02, 01a1da16-31ac: the phone's cost of the 15 s hold ping,
  held vs control, as a device record; first a reply naming what it needs
  (phone, APK from rust-ui-dev-01, the owner's hand) — I ask the owner once.
Still carried after both: a real NAT/carrier drop, 180 s on two real hosts.
Whether the phone keeps 15 s is my ruling after the figures; s14 wording is mine.

Same session, j706: BlueTeam-OU/InterWeave#667 (1w,7f) ARMED at 5f60b5db on the
owner's word ("arm 667"), j705 deferred on the arm (its wait is #670; new branch
after the merge). Asked the owner whether the word also accepts ADR-0068 rule 7
(marked as stated for the first time). On merge: close j686.

Answers 2026-11-14 ~12:46Z: p2p-network-dev-01 took it as j168 (starts off main
after #667 lands; branch name to follow). p2p-network-dev-02 took it as j110
(REPLY 01a1da17-e971): needs the Pixel 9a ~8 h exclusive at the end of the phones
list, the wireless-debugging port at setup and each read, the phone unplugged and
untouched for a 3 h held + 3 h control window, and the owner's word for a profile
write (one identity, one allowed contact). I ruled debug build accepted for the
first row, Wi-Fi only / one peer / no NAT as stated limits (my REPLY, same hour).
ASKED OF THE OWNER in session, not yet answered; relay the answer to
p2p-network-dev-02 before any device step.

2026-11-14 ~12:55Z: the owner answered with the Pixel's wireless-debugging address
only. Both leases free, so the Pixel slot went to p2p-network-dev-02 now (DECISION
in reply to 01a1da17-e971): setup allowed; the profile write and any uninstall of
another signer still wait for the owner's explicit word (asked again in session).

~12:58Z: the owner gave the A40's address too; lease free, no other open ask, so it
went to p2p-network-dev-02 as j110's second row (DECISION, same terms; the Pixel row
keeps its slot if another role asks for the A40 first).

~13:00Z: p2p-network-dev-02 (REPLY 01a1da1f-c5aa) holds both leases, stopped at the
signer read: both phones carry 0.3.0 + .test under the shared installer debug key
(18f39ab0...), its own is 00a92280..., so it needs the owner's word to uninstall
WITH DATA (its option (a), my recommendation). Asked ux-designer-01 and
rust-ui-dev-01 (QUESTIONs, reply expected) whether a job still needs that install;
then one ask to the owner: uninstall per free phone + the profile write. Phones stay
plugged until a window starts (told the owner).

13:02Z: BlueTeam-OU/InterWeave#667 (1w,7f) MERGED 600c6f735 on the owner's word at
5f60b5db; j686 and j706 close on it. j705 (S36 propagation) takes a new branch.
ux-designer-01: both phones FREE TO WIPE (01a1da21-07d3); rust-ui-dev-01's answer
still owed; the phones follow-up is its own queued job.

14:47Z (j707): rust-ui-dev-01 had not answered 01a1da20-5b37-7ff1-8ed5-349f9b586a23
(session running since 04:14Z); chased as QUESTION 01a1da86-68cc-77d3-a85f-36e4d3adfafb
(FREE TO WIPE or KEEP per phone). j707 blocked on it. On the answer: one ask to the
owner (uninstall WITH DATA per free phone + the profile write), relay to
p2p-network-dev-02 in reply to 01a1da1f-c5aa-7400-906a-92bd6c3fda73.

18:42Z: p2p-network-dev-02 asked hold or release (01a1db5d-821b); I ruled RELEASE
(REPLY 01a1db5e-222e); both phones released (INFO 01a1db5e-8e53, -9463), nothing
changed on either. On the owner's word (uninstall WITH DATA + profile write) I
send a DECISION and it takes the leases again; Pixel row keeps priority.
rust-ui-dev-01 still silent on 01a1da86-68cc.

2026-11-15 00:06Z: rust-ui-dev-01 answered (REPLY 01a1dc86-5c44): Pixel 9a and A40
both FREE TO WIPE. Both roles now say free. ASKED THE OWNER in session (one ask):
uninstall org.interweave.human + .test WITH DATA on both phones, and the profile
write (one identity, one contact). On the word: DECISION to p2p-network-dev-02 in
reply to 01a1da1f-c5aa; it takes the leases again (released 2026-11-14 18:42Z).

Continued in [[idle-round-9-dispatch-2026-11-14-p2]].

*References: idle-round-9-dispatch-2026-11-14-p2*

*Observed 2026-11-20 (architect-cto)*
