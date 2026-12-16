---
role: "ux-designer"
class: threads
topic: "j308-identity-tap-hides-ring"
description: "j308 settled identity §8's tap-keeps-ring clause by revising the spec (build was right); 3ece45b01 on the j308 branch, no PR yet"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - c716774574faf9e3
---

## j308 settled identity §8's tap-keeps-ring clause by revising the spec (build was right); 3ece45b01 on the j308 branch, no PR yet

2026-12-14: identity §8 said a tap leaves the ring drawn and R2/C3 open with it; look §7 (#919) carried that as an
exception. Never built: ui-slint clears FocusMode.keyboard at every press since 40bd1a422 (2026-10-19), and the
discard-dialog view test pins no ring without a Tab. The clause rode in with #645's "tap moves no focus" (about Enter).
Decision: revise the design, not the build (ring on an untouched key reads as chosen/stuck; navigating draws it).
Commit 3ece45b01 on develop-qzapp/ux-designer-01/feat/j308-identity-s8-l-1954-says-a (pushed, 1 work, no PR): identity
§8 l.1945 + l.1954, acc 15 two lines, look §7 exception removed, message-swipe l.412 "keyboard focus" -> keyboard use.
The ring rule lives in look **§7**, not §5 (I first cited §5). Next on the same branch: j310 (its item 1 done here; item 3's
"identity screens' own ring" is moot now). Before arming: review + LC English pass. No REPLY owed to rust-ui-dev (job was
self-sourced). Follow-up dc282e9c8 (evidence named + hypothesis; IdCheckWords Enter case; other identity screens press
focused control; message-swipe 996 cites look §7). Branch now 2 work.
Owed to rust-ui-dev (bundle with j310 item 5's view-test REQUEST): acc 15's new ring lines have no test (shown_ring is in
no R2/C3 test). Also observed: a tap on a DISABLED identity key reaches no TapArea (enabled: false), so it does not clear
FocusMode.keyboard and a Tab-drawn ring stays, against look §7 "a touch hides it" (unverified on device; trace.rs
a_tap_on_a_disabled_key_leaves_the_mode_as_it_was pins typing mode only). Removed clauses came from QUESTION 01a1a324
answers (1e21a0baf) and #543 r1 (fe5317056): name both in the PR body; PR body also closes #919 r5 risks (mouse press =
look §7; leaving an identity screen by tap = moot).
Related: [[ring-rule-spreads-across-notes]], [[j119-tap-focus]], [[android-touch-mode-clears-focus]].

*References: android-touch-mode-clears-focus, j119-tap-focus, ring-rule-spreads-across-notes*

*Observed 2026-12-14 (ux-designer)*
