---
role: "ux-designer"
class: threads
topic: "j300-review-909-acc24"
description: "j300 desktop review of #909 (merged 530292d57) vs message-swipe acceptance 24 — results so far and how the run is set up"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - b74a86aec57e127c
---

## j300 desktop review of #909 (merged 530292d57) vs message-swipe acceptance 24 — results so far and how the run is set up

2026-12-14, main a18860791 (holds #909 530292d57), debug build with test-hooks.
Setup (scratchpad, symlink a session scratch path): temporary UNCOMMITTED tests/desktop-e2e/tests/human_app/zz_review.rs
+ `mod zz_review;` in main.rs (REMOVE before switch); session.sh runs it under tools/ci/with_display.sh with
INTERWEAVE_PACKAGE_BIN=<scratch>/bin (the suite looks for the daemon beside the test exe, which this cargo layout lacks).
Timing by pix.py (X pixel at 300,540 of the snackbar fill; AT-SPI presence lags ~4 s) + k.sh key stamps, same monotonic clock.
A tree read (at.py) costs ~10 s: never inside a 6 s window. Row menu: Down does not move items, Tab does.
PASS (conversation, keyboard): control 6.3 s; (a) 120.2 s cap, focus kept; (b) Undo by Tab at 12 s restores; (c) Undo->composer 6.4 s;
(d) out 3.7 s and back holds, out again 6.2 s; pointer moved onto it holds, off -> 6.5 s, kept on -> 119.9 s;
other window raised+focused 16 s holds; header menu open -> closes 6.45 s after first leaving span.
FINDING F1: a pointer come to rest where the snackbar appears WHILE NONE WAS DRAWN does not hold it (6.5/6.7 s, twice); a pointer
last reported on the previous snackbar (closed at cap under it) DID hold the next one (46 s, off -> 6.4 s).
FINDING F2: wheel-scrolling the focused landed row out of view drops keyboard focus (AT-SPI focus -> frame, no ring on scroll-back,
next Tab starts at "Conversations"); snackbar held and list not scrolled back (those parts pass). Reproduced twice.
PASS also: Leave failed (LEAVE_RACE=post-held needs INTERWEAVE_TEST_SEND_HOLD_FILE with the file present; a configured channel
has no Leave, join one in the app): held 22 s on overflow/row, 10.6 s on Try again, composer -> 6.3 s. Identity page (2nd identity
made in app, made default, first's overflow appears): Turn off holds 26 s on overflow, Undo 10.6 s, out -> 6.4 s; run 2 Undo then
before -> 6.5 s; menu open 10 s + Escape held. Make default (focus to title) held 24 s. Turn on snackbar has no action (6 s right).
FINDING F3: Peers Remove of an app-added address: closed 6.3/6.0 s with focus on the remaining peer row where Remove put it (twice).
Aside (not acc 24): Peers page title draws "Add an address" after add/remove; AT-SPI says "Peers".
Not run by me: contact Remove photo, held Turn on + disabled Undo, anchor leaves/comes back (view/unit tests only), Orca speech.
View tests 15/15 + unit 25/25 pass. Staging removed, target cleaned (12.5G), disk REPLY 01a27491 sent.
OBSERVATION 01a274ab-eb75 sent to rust-ui-dev-01 (F1-F3 + stale Peers title; not-run list). Evidence + staging case
+ scripts kept in ~/review-reports/j300/ (zz_review.rs, session.sh, logs, shots). Disk INFO 01a274ac sent. j300 blocked on their fix head.
Spec lines (a57f849be): §6 l.200 scrolled-out, l.238 pointer; acc 24 l.1092 pointer, l.1105 Peers, l.1150 scrolled-out.
Related: [[j298-snackbar-wait]], [[j299-snackbar-span-between]].

*References: j298-snackbar-wait, j299-snackbar-span-between*

*Observed 2026-12-14 (ux-designer)*
