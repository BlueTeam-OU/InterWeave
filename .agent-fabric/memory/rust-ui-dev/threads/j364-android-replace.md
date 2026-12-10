---
role: "rust-ui-dev"
class: threads
topic: "j364-android-replace"
description: "j364 Android Replace: branch state, host tests, device cases; Android first identity has no card so no Replace until a name is saved"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 385b29a62d664d1d
---

## j364 Android Replace: branch state, host tests, device cases; Android first identity has no card so no Replace until a name is saved

j364 (architect-cto REQUEST 01a2451e): Replace on Android, part 1 added identity, part 2 first identity.
Branch develop-qzapp/rust-ui-dev-01/feat/j364-android-the-replacement-tested-and-run (j359-android-rest merged in, so one PR carries both).
- Host tests: crates/human/android-platform/tests/replacing.rs (three tests: added replace, stop after the seal and before the add -> Unfinished at next start -> Finish, first identity turned off + ReplacedBy). Stop with hub.hold_turns_for_test: the act's one poll seals the key and asks the list; the add is sent by the next start's settle (review r1 F2); always Unfinished.
- Part 2 code: Service rosters .replacing_first() (service.rs both sites), ViewSide::replacing_first, activity.rs calls it.
- Device cases in tests/android-e2e/tests/identity_change.rs: added replace PASS on A40 2026-12-06 (APK e2140d9bd).

Trap (A40 run 1): Android onboarding writes NO own card, so the first identity's row has no card_name and ui-model offers_replace refuses it (identity-key 5.1, acceptance 21). Held alone, open_identities_page lands on Your card (no identities-row:0). The case saves a name first where Replace is missing. A failed first-identity case leaves the first's key at state/profiles/human-android/case-first-key.kept: move it back to endpoint-keys/<first id>.key (scratch j364 repair-inner.sh, FIRST_ID from config.yaml).

2026-12-06 ~20:50Z: PR #851 (11 work, 4 fix) ARMED at 13b66ece8 on the count rule after 3 review rounds (r1 F1 P2 device-case Save path + F2 P3 doc; r2 F3 P3 module doc; r3 clean). A40: added case PASS (APK e2140d9bd), first case PASS twice (case binaries 7e65c3b31, 1bdd44d54). The A40's first identity now has a card name (first+6 digits). Release INFO 01a24d00 sent to architect-cto-01. After merge: REPLY to REQUEST 01a2451e naming #851 and its tests, then fabric-jobs done j364; j359 stays (Pixel, Move). Review-brief traps: a re-review needs mode re-review, card_base (first round base on main) and previous_findings (the prior report file).

2026-12-06: #851 MERGED ea0d61dbc. Delivery REPLY 01a24d53 to architect-cto-01 (forced; no session then). j364 done.

*Observed 2026-12-06 (rust-ui-dev)*
