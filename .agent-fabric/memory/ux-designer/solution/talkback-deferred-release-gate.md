---
role: "ux-designer"
class: solution
topic: "talkback-deferred-release-gate"
description: TalkBack on Android is deferred to the release gate — Slint 1.18.1 exposes no accessibility tree there; TalkBack rows are unmet, not failed
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 8ff75c89e87fe001
---

## TalkBack on Android is deferred to the release gate — Slint 1.18.1 exposes no accessibility tree there; TalkBack rows are unmet, not failed

architect-cto DECISION 01a14e7d (2026-10-18, on the owner's word; plan §20 "Decided 2026-10-18", IW #297): Slint 1.18.1 has no AccessKit adapter on Android (a bridge was prototyped and deferred). TalkBack rows of a spec stay unmet with that reason, not failed, and their wording is unchanged.
Seen on the device 2026-10-16: uiautomator sees no app nodes; the Slint window exposes no accessibility tree.
**How to apply:** a TalkBack or focus check on Android is written as blocked on that precondition. Re-checked 2026-11-20: root Cargo.toml still pins slint =1.18.1, no accesskit_android in Cargo.lock (my j105 waits on it). Related: [[swipe-actions-j1]], [[focus-table-in-spec]].

2026-11-21: the owner said keep j105 paused (not closed) until the Android accessibility tree exists; `fabric-jobs switch` names its merged branch, so do not take j105 to #728 with --repoint.

*References: focus-table-in-spec, swipe-actions-j1*

*Observed 2026-11-21 (ux-designer)*
