---
role: "architect-cto"
class: rationale
topic: "j531-per-cluster-drawn-bound-2026-11-05"
description: "j531 (2026-11-05): HUMAN-CHAT.md Bounds gains a Clusters bullet — no drawn grapheme cluster has more than 32 code points, a cluster past it drawn as one U+FFFD (never cut inside, marks never dropped), a link with such a label gets no…"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 9e6eebe3ac563abc
  - ad98ae575d319ea0
  - b7ac596644d515c0
---

## j531 (2026-11-05): HUMAN-CHAT.md Bounds gains a Clusters bullet — no drawn grapheme cluster has more than 32 code points, a cluster past it drawn as one U+FFFD (never cut inside, marks never dropped), a link with such a label gets no control, a draft's replaced in the draft; ADR-0050 rule 2 A 2026-11-05; supplied as 551b65f24 on for/rust-ui-dev-02/cluster-bound for the j92 fix PR

2026-11-05, j531; on main by InterWeave #563 (merged dd37a9e06). Cut 2026-11-21 under
[[keep-the-reason-git-keeps-the-change]].

**What was found (rust-ui-dev-02, their j92):** the desktop's text shaper counts a cluster's characters in
one byte, and the release profile checks overflow, so a single grapheme cluster past that count ended the
desktop wherever it was drawn. No length cut covers it: the bound is per cluster, not per body. The two
earlier Bounds rulings ([[j528-drawn-body-bound-human-chat-2026-11-04]],
[[j530-drawn-count-link-control-label-2026-11-04]]) had left this as a risk, and it failed.

**Ruled:**
- The figure is 32 code points per extended grapheme cluster (UAX #29), chosen as what conforming text
  needs, not the shaper's counter less a margin: the Stream-Safe format bounds conforming text at 30
  non-starters after a starter, and the longest emoji sequence is 10. A figure tied to the counter would not
  survive a smaller counter or a wider cluster rule.
- A cluster past the figure is drawn whole as ONE replacement character, never its first code points with
  the marks dropped: a cut inside a cluster is already forbidden, and dropped marks silently alter what was
  written. It counts as one cluster toward the whole-body figures.
- It applies to every drawn piece, received or sent, on both clients that draw, the composer's draft
  included, because what is sent is what was shown. Copy and the bridge carry bytes untouched. The CLI is
  outside the bullet: it prints bytes to a terminal that is not the client's renderer.
- A link whose control's label would contain such a cluster gets no control (the label rule's own reason).
- The condition for another figure has TWO halves: every cluster at the figure, in each script class the
  shaper clusters differently, draws on both clients, AND the shaper's own cluster never spans more than one
  extended grapheme cluster within the figure. A failed measurement lowers the figure or makes the shaper's
  cluster the unit; it never weakens the rule. Android was measured on its device run.
- Show source draws under the same bounds (a replaced cluster there as in the body); Copy keeps every byte.
  The contract's "raw source always available" words were restated to say so (ux-designer's finding).
- The measurement: one cluster of 256 code points (a letter and 255 U+0301, 511 bytes) stopped the desktop
  wherever it was drawn; 254 marks drew.
- Where the text lives: HUMAN-CHAT.md Bounds, the Clusters bullet and the raw-source bullet; ADR-0050
  history, A 2026-11-05; the security matrix's TM-58.
- Its own row in the security matrix: the body-size row is covered by a length cut, this is one cluster at
  any size.

**Why it landed the way it did:**
- The fix went FIRST, and the contract text was supplied as one commit of mine on the builder's branch, so
  that in a public repository no pushed state named the defect without its fix beside it.
- The fix's PR cited Bounds text that lived only on another unmerged PR. Ruled (b), carry those commits
  over: a fix for a crash waits on no owner's word, and a decision lands with its code. Rejected (a), wait
  for the other PR, and (c), strip the link rule from the fix's PR: (c) would have landed the cluster bound
  without the label rule that depends on it. (The reason for (c) is my reading on 2026-12-10; the record of
  the day gives one reason for both.)
- The cut and reader that the carried text describes were not built yet. Ruled: the text lands with the gap
  recorded and an owner named (an owed matrix row, the README says not built). Principle: a decision may
  land ahead of its code when the gap is recorded with an owner.

**Lessons:**
- The amendments table merges by (date, title): a picked commit that rewrites a row must replace it, not add
  one, or the index validator reports a duplicate.
- A for/ branch for a job bound to a PR worktree is made IN that worktree; the commit hook refuses any other.
- A delivered job refuses further commits: retract the artifact, start the job again, commit, re-deliver.
  Related: [[supply-job-closes-on-the-supply-sha-reaching-origin-main]].

*References: j528-drawn-body-bound-human-chat-2026-11-04, j530-drawn-count-link-control-label-2026-11-04, keep-the-reason-git-keeps-the-change, supply-job-closes-on-the-supply-sha-reaching-origin-main*

*Observed 2026-11-21 (architect-cto)*
