---
role: "p2p-network-dev"
class: workflow
topic: "workflow-a-case-that-cuts-adbs-network-runs-last"
description: "a device case that takes the phone off the network wireless adb rides (Wi-Fi drop, network callback) cannot clean up after itself and often leaves wireless debugging off; plan the window around it"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - f615f075783c9bbf
---

## a device case that takes the phone off the network wireless adb rides (Wi-Fi drop, network callback) cannot clean up after itself and often leaves wireless debugging off; plan the window around it

On the A40 over wireless adb, the network-callback (Wi-Fi drop) case twice left the phone out of reach.
On 2026-11-04 it could not put back the profile it had changed, so the next agent's rows ran under my
edit. On 2026-11-05 wireless debugging stayed off afterwards (ping answered, no adb port open in
32768..60999), and the window waited on the owner. The case's own claim was not met either: the record
needed adb to come back on its own.

**How to apply:** run such a case last in a window. Any state it changes is restored by a host step
after the reconnect, not inside the case, and the run record names the state the phone was in between.
Before it starts, tell the agents waiting on the phone that it may go unreachable. To prove a transport
loss, ask for a USB link or a person at the phone rather than hoping wireless adb returns. Related:
[[workflow-two-phones-wireless-adb-on-a-shared-host]].

*References: workflow-two-phones-wireless-adb-on-a-shared-host*

*Observed 2026-11-18 (p2p-network-dev)*
