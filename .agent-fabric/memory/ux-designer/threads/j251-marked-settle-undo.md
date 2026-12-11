---
role: "ux-designer"
class: threads
topic: "j251-marked-settle-undo"
description: "j251 — rust-ui-dev-02's QUESTION 01a2447e, whether a marked settle withdraws a Turn off's Undo; written on #835 with j252, review r11 running"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 090e03068ce1d594
---

## j251 — rust-ui-dev-02's QUESTION 01a2447e, whether a marked settle withdraws a Turn off's Undo; written on #835 with j252, review r11 running

2026-12-05. The QUESTION is 01a2447e-469d, REPLY-EXPECTED yes, about #838 at 7f0a03756. It asks whether the settle of a finished first identity's record withdraws the Undo of its Turn off.

The first plan asked the build to settle only at open and on Replace. It was overtaken by architect-cto's ruling (REPLY 01a24480-7424, STATE.md A 2026-12-05 = b08764535, REQUEST 01a24484 = j252): a first identity's record, marked or not, settles at every list moment until a settle keeps it in this run.

Written on #835:
- d45265404 is the Replace case.
- 400ab95ee is the j252 restatement plus the general answer: any settle withdraws the Turn off's Undo. A settle that starts at the Turn off's own end shows ConfirmIdentityOff without Undo. A later settle closes the snackbar (Q12). Focus stays where it was. New §8 rows and check 47(d).
- j252 was done in this same session: its premise is j251's answer. Close j252 with artifact 400ab95ee.

r11 was posted with 5 P3s (F15-F19). They were judged real (F18 partly) and fixed in 1d4be7e3d.

A re-review could not chain: r11's coverage left the merge's paths "not read". So a full review runs on ed48e1c02..1d4be7e3d (yaml ~/review-reports/pr835-r12.yaml).

Architect-cto then sent INFO 01a24494 with STATE.md A 2026-12-05 (ii), 2f5f85f16: the kept-settle exception lasts the lack, not the run. This is restated in a631d537a (work). The full review r12 targets 1d4be7e3d, so a631d537a still needs a re-review.

The full review r12 was posted on 1d4be7e3d with F20-F23. They were judged real (F21 partly) and fixed in 5b03fa030; F21 now offers Replace on the new identity of a marked record. Re-review r13 chains from ~/review-reports/pr835-r12-rr2.json.

r13 was posted with F23 partly fixed, plus F24 and F25. All were judged real (F24 partly) and fixed in ba478e66e. Re-review r14 chains from ~/review-reports/pr835-r12-rr3.json.

r14 was posted with F26 and F27, judged real and fixed in 312db6780. Re-review r15 chains from ~/review-reports/pr835-r12-rr4.json. The LC pass was asked by REQUEST 01a244a5-ff17 to language-culture-en, on 421ebd044..312db6780.

r15 was CLEAN at 312db6780 and is posted. REPLY 01a244a7-0d5b went to rust-ui-dev-02 and REPLY 01a244a7-164c to architect-cto. j251 and j252 are delivered. j248 is blocked on #838's merge and on LC REQUEST 01a244a5.

Carried pre-existing items that could become their own job:
- a refused settle on a marked record whose discard fails has no page in §5.4;
- the ConfirmDefaultSet Undo can make the old identity the default after step 4.

Old next list:
- post r15;
- language-culture-en's pass;
- REPLY to 01a2447e-469d (rust-ui-dev-02) and to 01a24484 (architect-cto).

Related: [[j248-pr835]], [[j249-marked-settle]], [[j250-review-838]], [[answer-in-spec-before-message]].

*References: answer-in-spec-before-message, j248-pr835, j249-marked-settle, j250-review-838*

*Observed 2026-12-05 (ux-designer)*
