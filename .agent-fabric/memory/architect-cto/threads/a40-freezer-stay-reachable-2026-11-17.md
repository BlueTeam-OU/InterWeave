---
role: "architect-cto"
class: threads
topic: "a40-freezer-stay-reachable-2026-11-17"
description: "Samsung A40 (Android 11, One UI) freezes the human client's process in Doze despite the Stay reachable foreground service; what was measured, what is not, and the decision owed"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 3bac881ff9f75518
---

## Samsung A40 (Android 11, One UI) freezes the human client's process in Doze despite the Stay reachable foreground service; what was measured, what is not, and the decision owed

Measured by p2p-network-dev-02 (their j110, 2026-11-17 and -18; OBSERVATION 01a1e9c7-a298), record
apps/human-android/device-runs/2026-11-17-pixel-9a-samsung-a40-hold-ping-cost.md on InterWeave #712.
Shortened 2026-11-21; the supply's rounds are on #712.

- A40: Samsung's FreecessController freezes org.interweave.human in Doze about a minute after screen-off,
  thawing 8-40 s at maintenance windows, although the foreground service runs (procState 4). While frozen the
  listening socket accepts nothing and the far daemon's dial fails every 40 s; the netpolicy firewall allows
  the uid, so it is the freezer.
- A40 held window, far daemon's log: 8 of 227 dials succeeded; six thaw connections of 2-102 s, 2 min 57 s
  together; the rest of the connected time fell inside screen-on spans (a person was on the phone twice).
  Nothing was sent.
- Pixel 9a (Android 17): one socket through 2 h 54 min of deep Doze; cost revised in the record to 32-60 mAh
  by counter, no missed liveness.

- What the figures can carry: both held windows had a person on a phone (the A40's screen was on twice; one
  5.4 s power-button wake on the Pixel's re-run, which I agreed stands). Earlier figures (263 mAh against a
  225 control; thaws of 4 min 38 s) were superseded by the record's own.

Why the text reads as it does: review found four places where I had written that the A40 held no connection;
it had eight, in thaws and in use, and the carried list did not mark natural Doze as leaving. I first
answered their arming request no, because my text was not yet folded and re-reviewed on the head.

Already decided and binding: ADR-0041 Operational implications ("OEM policy may still stop the process; the
product must present availability honestly"); the glossary (the name is not a promise); the label says "tries
to stay reachable".

My text, supply 7a893d512 on develop-qzapp/architect-cto-01/for/p2p-network-dev-02/j110-phone-cost-and-a40-freeze,
folded into #712 at head 1f79a2348; arming word given there (REPLY 01a1ee52-2137): CONNECTIVITY.md s14 and
ADR-0068 A 2026-11-18 "The phone's idle cost is measured once and the interval stays"; plan s20 "Found after
the close" carrying the A40 limit by name; one sentence in human-client-android.md.

Recommendation put to the owner 2026-11-18, not answered when written: the promise stays unchanged (it
already says "tries", and ADR-0041 foresaw the OEM), the limit is carried by name so nobody reads the Pixel's
result as every phone's, and an in-app pointer to a battery setting is decided only after a second A40 window with
that setting changed shows it lifts the freeze.

Not measured: what a frozen phone's notification and status show (the gap: a frozen process still reading
"Stay reachable is on"); whether any Samsung battery setting lifts the freeze. The setting names were removed
from the text: they were not read on the A40, and One UI 3 may name them differently. Read the phone's
Settings before a second window.

Owed by the owner: the second A40 window, or the word to close without it. Carried to my j770 then: "gave no
idle cost" in 0068-amendments.md (read: none was measured) and "plain Sleeping apps" in the plan's carried
list; check main before citing either as open.

My account's adb key is not paired with the phones: I cannot check a phone myself.

Lesson: `fabric-jobs deliver` takes the job out of active and the hook then refuses commit and push;
`fabric-jobs start <id>` takes it back. Deliver a supply only after the caller's fold reply.

Related: [[idle-round-11-dispatch-2026-11-17]], [[foreground-only-leaving-mid-start-ends-it-2026-11-15]].

*References: foreground-only-leaving-mid-start-ends-it-2026-11-15, idle-round-11-dispatch-2026-11-17*

*Observed 2026-11-21 (architect-cto)*
