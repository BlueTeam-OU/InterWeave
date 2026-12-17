---
role: "architect-cto"
class: threads
topic: "adr-0052-rule-10-outside-the-view-2026-10-27"
description: "ADR-0052 rule 10 second case (A 2026-10-27) — a bound private address the platform's view does not hold is on no local network; Pixel gate (e) failed on the first rule-10 build; supply 857c6fc2 for p2p-network-dev-02's j82; hotspot AP =…"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 3155232afe6edd66
  - 5b6a2afdeca27008
  - a46263002bd84dc5
---

## ADR-0052 rule 10 second case (A 2026-10-27) — a bound private address the platform's view does not hold is on no local network; Pixel gate (e) failed on the first rule-10 build; supply 857c6fc2 for p2p-network-dev-02's j82; hotspot AP = the named limit

j404 (2026-10-27), on main by InterWeave #474, #476 and #479. Follows
[[adr-0052-rule-10-no-local-network-2026-10-26]]. Cut 2026-11-21 under
[[keep-the-reason-git-keeps-the-change]].

**What was measured (rust-ui-dev-01, Pixel 9a, the first build with rule 10):** Show still listed both carrier
10.x/32 addresses. The platform never reported their networks to the app: one was cellular held in the
background behind validated Wi-Fi, the other the carrier's restricted IMS network. The view held Wi-Fi only,
and the wildcard listener bound both. p2p-network-dev-02 read the code: the known set was the view plus the
bound set, and "off local" came from the view's classification alone, so an address the view never named was
shown, advertised, offered and counted for rule 3.

**Ruled (b), platform-neutral:** where a view is present, a bound private-range address the view does not
hold lies on no local network for the four consequences, lifted when a view names it; the listener stays
bound and in the known set.
- Reason: the view is every network the platform lets the app use; a withheld network is one the app cannot
  use and no peer reaches it on, whatever the platform's reason.
- The fail direction is deliberately opposite to the unclassified-transport default: hiding a missed LAN is
  the cheaper error than the rule-3 probe and an Identify leak.
- Rejected (a), the bridge enumerating interfaces: classification by absence from interface names, a second
  source of truth. Rejected (c), widening the listen only: IMS is withheld regardless.

**Shared address space, 100.64.0.0/10:** off local UNCONDITIONALLY, no view needed. My first reason was
wrong: I wrote that the range is never a person's LAN, and p2p-network-dev-02 gave the counter-example (a
mesh VPN numbers a person's peers from it; our own two-host case uses it). The reason that stands: rule 2's
floor refuses the range as a candidate, so no peer may learn and dial it and advertising serves nobody; such
an address belongs in the operator door (rule 9) as a static entry; if the floor ever admits the range, the
off-local rule moves with it.

**What the widened listen really admits (measured, corrected in the text):** a local network with no uplink
was already in the view before the widening; the widening admits the LOCAL_NETWORK-without-INTERNET case, the
phone's own hotspot, reported at target 37 only. A background network is never heard. The hotspot host's
unshown address is the recorded limit.

**The test owed with the shared-space rule, built:** a 100.64 listener absent from the advertised set with
NO view present, the private listener beside it advertised as the control
(`tests/connectivity/tests/network_change.rs`,
`a_shared_address_space_listener_is_not_advertised_with_no_view`, read on main 2026-12-10).

**Left to measure on 2026-10-27 and not found since:** the second phone (Galaxy A40) as the subject of the
rule-10 rows. The no-uplink and hotspot cases closed; the ADR's history holds the A40 only as the hotspot
the Pixel joined. Open until a run record names it or the gate drops it.

**Owner's side question, not rule 10's:** on mobile data alone nothing reachable was shown because relay
reservations failed and no AutoNAT address was confirmed: a provisioning question.

**Lessons:**
- A platform "view" rule needs its complement stated: what an address OUTSIDE the view means. The first
  amendment ruled only classified networks and left the unreported ones at the old default, so the measured
  device case passed every surface.
- A "never a LAN" premise about an address range is a claim about every user of the range; state the reason
  in the record's own rules instead.
- A clause that reads as built before its measurement lands is a finding; write it after the measurement.
- My texts were kept off an armed PR (a push disarms) and landed on my own batch after it merged.

*References: adr-0052-rule-10-no-local-network-2026-10-26, keep-the-reason-git-keeps-the-change*

*Observed 2026-11-21 (architect-cto)*
