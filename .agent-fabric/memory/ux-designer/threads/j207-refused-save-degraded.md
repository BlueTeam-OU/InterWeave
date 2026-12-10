---
role: "ux-designer"
class: threads
topic: "j207-refused-save-degraded"
description: "j207: cards 5.2 'While Save runs, and a Save that writes nothing' on #788 (1d4011c99, 6ddfe4215)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - ab7ef203b39bc7f6
---

## j207: cards 5.2 'While Save runs, and a Save that writes nothing' on #788 (1d4011c99, 6ddfe4215)

j207 (queued 2026-11-28 from #788, U6): design what the card editor shows when a Save is refused by the store
(degraded store), together with its other failed writes. Interim rule already in identities §15 and acceptance 11d
on #788 (e39e9c56e): a Save that wrote nothing never closes the editor or says the card was saved. Round 2's review
noted the interim requires no failure feedback, so j207 should name at least a failure text. Paused for j208.
Related: [[j206-add-screens-remove-gaps]].

Written 2026-11-28 on #788: 1d4011c99 + 6ddfe4215 (30 s bound on the photo wait). Rule: editor stays open until the
store answers (Save shows CardSaving, controls not operable, way of leaving held and acted on at the end);
refused Save keeps changes, CardNotSaved above Save focused, one text whatever the cause; unusable/late photo during
Save writes nothing (build today falls back to the old photo silently, facade.rs prepared.or(current.photo), and
closes the editor before the write, cards.rs SaveOwn: both rust-ui-dev's to change). Acceptance cards 28.
Round 7 brief: ~/review-reports/pr788-r7-brief.txt, rr7.json. Next: post r7, LC pass on CardSaving/CardNotSaved,
INFO to rust-ui-dev-02 (U6 answered).
Round 7 posted on 6ddfe421 (F14-F17 P3, judged real/partly), fixed 907769c04: CardNotSavedPhoto (announced, replaces
PhotoUnusable's announcement), CardNotSavedPhotoSlow (photo kept preparing; timed-out Save never written later),
write given no editor bound by choice (a timeout would make an unknown outcome). Round 8 dispatched (pr788-rr8.json).
Round 8 posted on 907769c0 (F18 P3 stale photo lines; F17 partly), judged real, fixed bbfa0152b: photo lines become
CardNotSaved when the photo changes ("The line above Save" item, define once); waits after the photo named, no bound
as a stated exception with a 5 s hypothesis. Round 9 dispatched (pr788-rr9.json).
Round 9 posted on bbfa0152 (F17/F18 partly, F19 P3), fixed 569633bc3: 5 s bound on the facade queue before the
write (dropped Save = CardNotSaved), found-unusable turns the line into CardNotSavedPhoto, CardNotSaved row widened.
Round 10 dispatched (pr788-rr10.json). Lesson: a "swap to generic" fix must be checked against every event it covers.
Round 10 posted on 569633bc (F17-F19 fixed; F20/F21 P3), fixed a9dd28c31. Round 11 dispatched (pr788-rr11.json).
Round 11 posted on a9dd28c3 (no new finding; F21 partly), fixed 53926fa09. Round 12 dispatched (pr788-rr12.json).
Round 12 posted on 53926fa0: Finding none (clean). LC REQUEST 01a21ff1-432f to language-culture-en (4 strings); INFO 01a21ff1-4409 to rust-ui-dev-02 (U6 answered + build gaps). Waiting on LC pass before arming; #788 7 work under floor 8.
Fold 2026-11-28: LC pass 7da2981c7 (j483, "Your changes were not saved", "still on this page") read for meaning, conditions whole; merged c62aaa7ea on #788, pushed. Re-review r19 dispatched (chain pr788-full14-rr6.json, brief pr788-r19-brief.txt). Next: post r19, arm (8 work with LC's commit).
r19 posted on c62aaa7ea: Finding none (clean). ARMED #788 (9 work, 14 fix, 2 merge) 2026-11-28. Risk carried (unproven, r19 §3): CardSaving/CardNotSaved speak of 'your changes' while Save is never disabled, so a Save with no edit (e.g. degraded store) names changes that do not exist; settles on whether a no-change Save is written or a no-op that closes. Candidate follow-up job.
#788 merged a7ce3f752 2026-11-28; j207-j209 closed by sweep.

*References: j206-add-screens-remove-gaps*

*Observed 2026-11-28 (ux-designer)*
