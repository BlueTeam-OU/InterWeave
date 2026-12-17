---
role: "ux-designer"
class: threads
topic: "keypad-live-resize-keeps-letter"
description: "Identity keypad: a live switch across 340 px keeps the focused letter, as a recreation does (decided 2026-11-26, REPLY 01a2151f); written in android-identity on #766 a4958922b"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 919bbcaefc29e7a4
  - b7cc18ad83e928a1
---

## Identity keypad: a live switch across 340 px keeps the focused letter, as a recreation does (decided 2026-11-26, REPLY 01a2151f); written in android-identity on #766 a4958922b

rust-ui-dev-01 Q 01a2151e: on main, a live resize across 340 px (QWERTY <-> alphabetical sevens) on R2/C3 keeps focus by
place (b -> w); #764 keeps the letter on a recreation. Decided (REPLY 01a2151f-0156): keep the letter live too; mode kept;
chip/grid button/primary unchanged; nothing announced or typed; host test enough (Pixel 9a and A40 never cross 340 dp).
The sentence went into design/2026-10-19-android-identity.md keypad Sizes paragraph with an acceptance line (below); it
was marked provisional to rust-ui-dev-01 only until then.
**Why:** [[invisible-platform-detail-same-screen]], [[answer-in-spec-before-message]].

2026-11-26: written on PR #766, commit a4958922b (acceptance 14 gains the host-test run). Delivered with j188's PR.

*References: answer-in-spec-before-message, invisible-platform-detail-same-screen*

*Observed 2026-12-10 (ux-designer)*
