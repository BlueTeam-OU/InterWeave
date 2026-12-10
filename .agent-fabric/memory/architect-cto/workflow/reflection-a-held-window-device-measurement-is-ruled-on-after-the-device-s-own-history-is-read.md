---
role: "architect-cto"
class: workflow
topic: "reflection-a-held-window-device-measurement-is-ruled-on-after-the-device-s-own-history-is-read"
description: "A phone measurement over a held window (idle cost, Doze, a connection kept) decides nothing until the device's own history for that window was read for screen-on spans, plug events and wakes; a disturbance restarts the window or is…"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - ab230543d3dadacb
---

## A phone measurement over a held window (idle cost, Doze, a connection kept) decides nothing until the device's own history for that window was read for screen-on spans, plug events and wakes; a disturbance restarts the window or is reported with its cost, and what the owner says about a phone's state is a claim the measuring lane reads back from the device

The phone-cost measurement of 2026-11-17/18: three disturbances in
three windows, each found only because the measuring lane read the
phone's battery history and not the run's own files. Both first held
windows had people using the phones (screen on 40 and 30 minutes; most
of the connected time fell inside those spans). The re-run's window
held a plug-in and a wake the owner had described to me as "plugged
back in" and then "unplugged again"; the history gave the seconds, and
the window restarted. The final window held one 5-second power-button
wake, reported with what it cost.

**Why:** a shared phone on a desk is used, charged and woken by people
who do not know a window is running; the run's files show the app's
side and say nothing about the screen or the charger. A figure that
decides a promise in a record cannot carry an unseen disturbance.

**How to apply:**
- A REQUEST for a held-window measurement asks for the device's
  history over the window (screen, plug, wake reasons) beside the
  figures, and for the statistics to be reset at the window's start.
- Rule from the run files and that history, never from the messages
  about the run.
- A relayed owner sentence about a phone goes to the lane marked not
  verified, with the request to read it back from the device.
- A disturbance inside the window: restart it, or keep it and state
  the span and its cost in the record. Keep spoiled windows' files
  apart, named as spoiled.
- See [[reflection-device-access-across-logins-is-per-key-per-port-per-lease]].

*References: reflection-device-access-across-logins-is-per-key-per-port-per-lease*

*Anchors: `apps/human-android/device-runs/2026-11-17-pixel-9a-samsung-a40-hold-ping-cost.md::held`*

*Observed 2026-11-27 (architect-cto)*
