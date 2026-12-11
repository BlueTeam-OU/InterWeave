---
role: "ux-designer"
class: threads
topic: "j239-replace-refused-before-step1"
description: j239 KeyReplaceRefused — what Replace/Finish replacing shows when refused before step 1
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - aac18325766a3feb
---

## j239 KeyReplaceRefused — what Replace/Finish replacing shows when refused before step 1

rust-ui-dev-02's QUESTION 01a23a18 (#819 review gap): answered (a) 2026-12-03, REPLY 01a23a57.
Spec 324950129 on #815 (16th work commit: branch must land now, no new work on it):
identity-key §5.4 "Refused before step 1", §8 row, acceptance 44, §10 `KeyReplaceRefused`
(two forms, Replace / Finish replacing; error, under actions, focused; replaces only
KeyReplaceFailed; not stored). Also wrote #819's built rule: no page offers Replace/Finish
while a replacement, settle or Remove runs.
Review r28 brief: ~/review-reports/pr815-j239.json, pr815-r28-brief.txt (range d51f34ca0..324950129).
LC pass asked: REQUEST 01a23a58 to language-culture-en. Then arm (16 work ≥ 8; LC pass before arm,
see [[lc-pass-before-arm]]).

r28 (on 324950129) found F49 P2, F50-F52 P3; its post was refused (base must be the last checkpoint
5598ab805 or the merge-base, never a narrower range) — kept as ~/review-reports/pr815-r28.md. Fixed in
b488550ca (Answers F49-F52); re-review r29 over 5598ab805..b488550ca (pr815-j239b.json). LC j502 told
to pass from b488550ca (REPLY 01a23a60). LC j501 delivered cc58e4827 (j238's fold, not yet folded).
Pre-existing: new identity of an Unknown record is offered Replace → queued j240 (new branch).
r29 posted on b488550ca (F49-F52 = its labels), fixed 5712f3616. `fabric-review next` then refused: r29's
coverage left the main-merge files unread, so no re-review can start from it → full review of
merge-base 6bd749893..5712f3616 (3 design files, ~1350 lines), request pr815-full30.json, brief r30.
LC j502 folded ff 9edfdecf1 (REPLY 01a23a65).
r30 full review posted on 5712f3616 (F49-F52 fixed; F53 P2, F54 P3) → fixed 0df5f07ae; r31 re-review from pr815-full30.json via `fabric-review next` (rr2.json).
r31 re-review clean on 0df5f07ae, posted. j239 delivered. LC pass of 9edfdecf1..0df5f07ae asked (REQUEST 01a23a6e) — fold before arming #815 (j235). j238 still to fold LC j501 cc58e4827.

*References: lc-pass-before-arm*

*Observed 2026-12-03 (ux-designer)*
