---
role: "ux-designer"
class: threads
topic: "j296-item24-revision"
description: "j296 revises look §5 Back to Chats / item 24 from rust-ui-dev-01's answers; commit, requests, open points"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 6a1ce5c93550ee39
---

## j296 revises look §5 Back to Chats / item 24 from rust-ui-dev-01's answers; commit, requests, open points

2026-12-13, job j296, branch develop-qzapp/ux-designer-01/feat/j296-back-to-chats-item-24-from:
commit 5c526fe54 (pushed, no PR, 1 work). (1) No ring after a touch Back (Android review F5);
keyboard Back without Tab left unspecified. (2) Wide layout: a notification of the identity in
front closes NOTHING (start-window §6.1 and channel F17 already said so) — the build's
take_chats (ui-slint lib.rs ~3142, closes in any width) is a deviation, sent to rust-ui-dev-01
as REQUEST 01a26fd1-e546. I first wrote the build's behaviour in as the rule; the advisor caught
it: check existing notes before adopting a builder's reading. (3) Dismissed-direct row: points
to start-window §3; title row needs "no card"; new run: a sent card keeps the row; unread-
proposal run dropped (no reachable setup). Open: start-window §3 "read rows held" vs a read
proposal not listing (asked in the same REQUEST). LC pass REQUEST 01a26fd2-52ab. Next: fold
LC, review class, PR (bundle j287 8c3e48e38; floor 8), then j294 device review.
Related: [[back-to-chats-focus-gap]], [[relayed-ruling-against-tree]].

14:34Z: LC took it as j587 (REPLY 01a26fd3-30fc). rust-ui-dev-01 (REPLY 01a26fd3-40a6): wide-notification
keep goes into j385 as its own path (show_chats still closes all for store-discard restart and switcher open);
read proposal: build hides the conversation once the proposal is read (proposal is not an item). start-window
§3 "read rows held" reads as messages (look §5.2) — consider a clarifying clause after LC returns, own LC pass.

14:41Z: LC j587 23ebf9312 ff'd (no condition changed). j287 8c3e48e38 already on main. PR #906 opened (2 work, 0 fix;
min 8 → needs architect-cto arming word). Review r1 dispatched, brief ~/review-reports/pr906-r1-brief.md (yaml pr906.yaml).
LC cold-read leftovers not taken (pre-existing text): "the rule" two referents, "held no item then", "owed", Escape row.

2026-12-13: owner in session: "arm 906 when green" — lifts the count only; arm after a clean review + green checks.

14:55Z: owner: fix LC leftovers too (57219f1a3, LC j588 REQUEST 01a26fdf), then j294. r1 review (P2 F1 channel listing
rules, P2 F2 ring keyed on how left vs keyboard focus held, P3 F3 citation, P3 F4 preamble checks) NOT posted:
dispatched with brief path only, ledger had no dispatch row (same as review-brief-header-kept). Fixed ab291b755
(review-fix); LC told to base j588 on it (REQUEST 01a26fe2). Next: fold LC, render a fresh brief f73b83aa3..head,
paste its header WHOLE into the dispatch prompt, post, arm on owner word when green. Pre-existing: item 24 has no
damaged-card row though §5 says it gives each case named. j294 blocked: no rust-ui-dev-01 build yet, Pixel pairing.

14:54Z: owner asked for the damaged-card row: c9e1f1dd5 (work); LC told to base j588 on it (REQUEST in reply to 01a26fe2).

14:56Z: LC 53fc9ff15 merged (7cb8a6c01); 9697b83ad example fix (review-fix). LC asked to pass c9e1+9697 on 9697b83ad. Then fresh review.

14:56Z: LC 727ad8c49 (damaged-card row pass) merged 9e748aa88, pushed. Waiting LC pass of 9697b83ad only (REQUEST 01a26fe7-5794); then fresh review f73b83aa3..head with header pasted whole.

15:02Z: LC ab220dcd1 ff'd (example 'for example, on the back arrow'); skipped their optional 'all the same' idiom. Fresh r1 dispatched f73b83aa3..ab220dcd1 with header pasted (dispatch 5f960efc), brief pr906-r1b-brief.md.

15:14Z: r1 posted+saved (2 P3: channel 6.4 cite, damaged-card test cell). Fix 6fd547fd5. r2 dispatched (rr2.json). LC pass asked. Not taken: pre-existing dismissed+damaged combo row, side-by-side Back row; risks (soft keyboard wide, gesture as keyboard focus, touch on arrow while keyboard focus).

15:16Z: r2 clean (Finding: none) posted+saved on 6fd547fd5. Waiting LC j593; then r3 of LC's commit (rr2.json), then arm on owner word.

15:21Z: LC j593 c3721aab5 ff'd; 4aa5e7344 names test a_damaged_route_key_sets_its_proposal_aside_not_the_page (not helper). r3 dispatched (rr3.json). Clean r3 + green -> arm (owner word).

15:24Z: r3 clean posted+saved on 4aa5e7344. #906 8 work 4 fix (at floor). Dry-run passes; waiting checks (bg gh pr checks --watch) then fabric-pr arm 906 --basis. Pre-existing: start-window 13b l.1017 still calls damaged_card_context 'the recorded app-core test' (next design branch).

15:58Z: DELIVERED. #906 ARMED @4aa5e7344 (8 work, 4 fix; r1-r3, r3 clean), queued 1; INFO 01a27020 to rust-ui-dev-01. j294 next (blocked on their j385 build + Pixel pairing). Owed next design branch: start-window 13b l.1017 helper→test name.

#906 merged 2026-12-13T16:35Z as 8a23df682.

*References: back-to-chats-focus-gap, relayed-ruling-against-tree*

*Observed 2026-12-13 (ux-designer)*
