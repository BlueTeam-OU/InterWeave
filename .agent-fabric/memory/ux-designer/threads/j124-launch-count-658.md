---
role: "ux-designer"
class: threads
topic: "j124-launch-count-658"
description: "j124 delivered — #661 merged 05d38e9d5 (add-a-peer §5.1 / §8 item 12 after #658); follow-ups j127 (#676) and j129 (phone run)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 3fd39072465032ef
  - 4dec7b269fb7a84d
---

## j124 delivered — #661 merged 05d38e9d5 (add-a-peer §5.1 / §8 item 12 after #658); follow-ups j127 (#676) and j129 (phone run)

2026-11-13, PR #661 merged 05d38e9d5 on the owner's word "arm 661" (3 work, 5 fix; review rounds 4-5 clean). Branch develop-qzapp/ux-designer-01/feat/j124-j268-built-on-658-launch-count.
- #658 (4add2e9f8) read against §5.1: Root::attach counts from Chats showing, start_asked restarts it, closed menus count. Matches; not run on a phone.
- The rule it settled: [[window-remade-not-a-launch]].
- Two build gaps went to rust-ui-dev-01 as their j274/j275 (REQUESTs 01a1d5f2-c4ba, 01a1d5f8-0e36), built on #662: reattach resets owed_since; a recreated Activity no longer re-opens a deferred Connect.
- CI flake seen once: tests/android-e2e/tests/pairing.rs:219 (on_stand_ins_with_the_cache_on_and_neither_source_kept_nothing_dials); a re-run passed.
Next: item 12's rewrite is [[j127-item12-pr676]]; the phone run is j129 ([[j130-s51-after-678]] has its record).
Related: [[j121-launch-rule-pr655]], [[connect-owed-since-launch]], [[lc-pass-before-arm]], [[check-platform-option-lifetime]].

*References: check-platform-option-lifetime, connect-owed-since-launch, j121-launch-rule-pr655, j127-item12-pr676, j130-s51-after-678, lc-pass-before-arm, window-remade-not-a-launch*

*Observed 2026-11-20 (ux-designer)*
