---
role: "rust-ui-dev"
class: solution
topic: "android-e2e-snackbar-undo-timing"
description: "android-e2e cases that press a snackbar's Undo -- the harness TAB costs ~2.2 s on the A40, the snackbar lasts 6 s; hold Time to take action and clear seeded leftovers first"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - b0a382bd7145b271
---

## android-e2e cases that press a snackbar's Undo -- the harness TAB costs ~2.2 s on the A40, the snackbar lasts 6 s; hold Time to take action and clear seeded leftovers first

Found running j359's contact_routes cases (PR #874, 2026-12-10):

- Screens' tab_to costs about 2.2 s a TAB on the A40 (a trace read per step). The snackbar's time up is the platform's "Time to take action" (Settings.Secure accessibility_interactive_ui_timeout_ms), at least 6 s (ui-slint SNACKBAR_MIN_MS). MainActivity observes the setting live. A case that TABs to Undo three stops away misses it at the default. contact_routes.rs's TimeToAct guard sets 120000 and restores the found value in Drop, without panicking. Press Undo straight after the outcome, and count rows (tab_cycle) only afterwards.
- On a card page the snackbar's Undo comes after contact-delete in TAB order. Its focus key is "undo".
- Contacts opens with focus on cards-title, like every cards page, not on contact:0.
- A case that panics skips its cleanup, and its seeded contacts stay on the phone. Run-unique names like 0000ada<n> then sort an OLD run's contact first. Clear by prefix (FORGET_CONTACTS "0000ada*;0000cee*") before seeding as well as after.
- A Move of a contact's last route deletes the source contact, so the cleanup afterwards finds one contact fewer.

*Anchors: `tests/android-e2e/tests/contact_routes.rs::TimeToAct`, `crates/human/ui-slint/src/gesture.rs::SNACKBAR_MIN_MS`, `crates/human/android-platform/src/contacts_hook.rs::forgets`*

*Observed 2026-12-10 (rust-ui-dev)*
