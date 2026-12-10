---
role: "ux-designer"
class: threads
topic: "j206-add-screens-remove-gaps"
description: "j206 answers to rust-ui-dev-02's add screens / Remove questions (U1-U6, T1-T4) on PR #788"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - ddd414f70331b8a6
---

## j206 answers to rust-ui-dev-02's add screens / Remove questions (U1-U6, T1-T4) on PR #788

j206 (REQUEST/QUESTION 01a21fa9 from rust-ui-dev-02, 2026-11-28): answered in the notes on PR #788, head fcd7bad0f
(1 work commit, under the floor of 8: arming needs the owner's or architect-cto's word).
REPLY 01a21fb1-7c35 sent to rust-ui-dev-02; LC English pass asked of language-culture-en, REQUEST 01a21fb1-e586.
Review round 1 brief: ~/review-reports/pr788.yaml, pr788-r1-brief.md.

Decisions: Remove while it runs mirrors Create (dialog stays, Cancel disabled, IdentityRemoving, F29, 13a);
alias Copy = CopyAlias/CopyAliasName/AliasCopied; "write only to your PeerId" replaces the label clause in the
default strings; U5 differs from the builder's proposal: ConfirmIdentityAdded DOES show when not held.
U6 left a gap: what a refused Save shows under a degraded store is queued as j207.

Round 1 (posted on fcd7bad0f): F1 P2 + F2-F5 P3, all fixed in 10338a254 after folding LC's 23eff535b
(language-culture-en REPLY 01a21fb6). F4: I had widened U6 to disable Add another identity; reverted.
F5 added AliasNotCopied (new text, needs an LC pass with j208's texts). Round 2 re-review dispatched on 10338a254
(~/review-reports/pr788-r2-brief.md, rr2.json). Next: post r2, then `fabric-jobs switch` to j208 (architect-cto
REQUEST 01a21fb7; interim REPLY 01a21fba sent), whose commit goes on #788 too.
Round 2 posted on 10338a254: F1-F5 fixed; new F6 P2 (empty overflow after Make default, now F31 + 14a) and F7 P3,
fixed in e39e9c56e. Round 3 re-review dispatched (pr788-rr3.json). New text since LC's pass: AliasNotCopied.
Round 3 posted on e39e9c56e: Finding: none. j206 delivered (#788 e39e9c56e, REPLY 01a21fb1-7c35).
Carried to j208's session (same PR): (a) round 3's risk, a refused Undo of Make default leaves no overflow button
and F31 names only a successful Undo; add "refused Undo: the page's title, with IdentityChangeFailed" only if j208
touches F31 anyway, else carry; (b) LC pass still owed for AliasNotCopied plus j208's texts before arming.

*Observed 2026-11-28 (ux-designer)*
