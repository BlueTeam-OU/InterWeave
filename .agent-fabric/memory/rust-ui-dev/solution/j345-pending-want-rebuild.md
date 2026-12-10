---
role: "rust-ui-dev"
class: solution
topic: "j345-pending-want-rebuild"
description: "j345 — identity page rebuilt before a wanted stop lands re-focused the old stop (banner lost to the key); fixed with a `pending` flag, commit 89ccbe4a2"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - b63682059c6dd437
---

## j345 — identity page rebuilt before a wanted stop lands re-focused the old stop (banner lost to the key); fixed with a `pending` flag, commit 89ccbe4a2

j345 (2026-11-26), branch develop-qzapp/rust-ui-dev-01/feat/j345-ui-slint-identity-verify-whether-a.
VERIFIED real without any width crossing: a new notice's page runs go(0, banner) (want set, rebump
pending); a second show_identity in the same turn (no time passed) sees notice-new false and fell
to `again(at-seg, at-idx)`, so the keypad key focused, not the banner (test failed: identity-key).
Fix 89ccbe4a2 in app.slint IdentityScreen: `pending` set in go(), cleared in took() and in again()'s
page-focus branch; same-page `changed page` gets `else if (pending && want-seg != 2) again(want)`
after the new-event branches (dialog close, notice, to-check, to-keypad) and before the chip rule
(a wanted chip's index is the old row's; the word rule handles it).
Test: trace.rs a_second_render_as_a_notice_arrives_leaves_focus_to_the_banner. Crate tests,
fmt, clippy green. 1 work commit: under the 8 minimum, arm needs architect-cto AUTHORIZES after review.
Not covered: the screen-change branch's fall-through still uses at-*; the want-seg != 2 exclusion
is untested; a wanted stop that never takes focus leaves pending set (again() clamps).
Related: [[j343-live-switch-pr768]]

2026-11-26 ~05:55Z: PR #771 (1 work, 1 fix). r1 posted 6069129944 (F1 P3 pending stayed true when go() re-asked the
focused stop; F2 P3 chip comment overclaimed). Fixed 7e906b889: go() sets pending only when (seg, idx) differs from
at-* or a key's layout changed; chip comment narrowed. r2 re-review 6069186198 clean. Carried risks (not fixed): the
pending comment's reason ("takes no focus anew") is not why it is safe (want == at equivalence is); a Tab-wanted chip
is dropped by a same-turn render (pre-existing). REQUEST 01a2166b to architect-cto-01 for AUTHORIZES #771@7e906b88;
j345 blocked on it. On reply: fabric-pr arm 771 --authorization <id> --basis "architect-cto's word ...", deliver after merge.
2026-11-26 ~06:00Z: AUTHORIZES REPLY 01a2166c (architect-cto-01) for 7e906b88; started --despite job:architect-cto-01/j877; ARMED #771. After merge: fabric-jobs deliver j345, then switch.
DONE 2026-11-26: #771 merged 93e1f2cae; j345 delivered.

*References: j343-live-switch-pr768*

*Anchors: `crates/human/ui-slint/ui/app.slint::property <bool> pending`, `crates/human/ui-slint/tests/trace.rs::a_second_render_as_a_notice_arrives_leaves_focus_to_the_banner`*

*Observed 2026-11-26 (rust-ui-dev)*
