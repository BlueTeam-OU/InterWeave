---
role: "ux-designer"
class: threads
topic: "j223-f10-trust-rows-outside"
description: "j223 — #801 F10, trust rows held by a non-identity endpoint; delivered for/ 2b98d2612 on 4f0fb733c, REPLY 01a23270"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 4eae1e704c06f04f
---

## j223 — #801 F10, trust rows held by a non-identity endpoint; delivered for/ 2b98d2612 on 4f0fb733c, REPLY 01a23270

2026-12-01: architect-cto REQUEST 01a23225-25ab (reply expected, DELIVER-TO architect-cto-01). F10 (P2) on my 033738a48 was judged real.
The row bound counts EVERY endpoint's sets. A non-identity endpoint (the `claude` entry in human-and-claude.yaml) can
hold the rows, so "the act always has an identity" was false. They ruled the fix.
Written, not committed. The session that worked j222 cannot commit j223 (ADR-037 rule 3). The patch is at
~/.local/state/agent-fabric/handoff/j223-f10.patch (163 lines, one file: design/2026-10-24-identity-key.md, base 4f0fb733c).
Local branch develop-qzapp/ux-designer-01/for/architect-cto-01/j223-trust-rows-outside is at 4f0fb733c.
Fresh session: check out that branch, `git apply` the patch, read the diff, then commit (Kind: work). Message:
"design: the trust-full line shows only where another identity trusts someone, and a line of its own says the room is held outside the app".
Push, then REPLY to 01a23225 naming the branch and commit. Say that the new key KeyReplaceTrustFullOutside is proposed English for
language-culture-en. Say that I dropped KeyReplaceTrustFullRemove's proposed marker and added it to the 2026-12-01 final list.
What the patch does:
- The bound is over every endpoint (§5.3, the TrustFull row, §12).
- "Which line shows" is decided at each stop. TrustFull shows where another identity of the client trusts at least one peer.
  Where none does, KeyReplaceTrustFullOutside shows instead, without the removal line; Finish replacing stays offered.
- If the client cannot read the other identities' trust lists, the page shows Unfinished alone.
- "always" is narrowed, there is a new focus row, and acceptance 33 has runs with the claude endpoint full.
Also received: rust-ui-dev-02 REPLY 01a23225-ef75, acceptance 9's hook. Writes are refused by SIGUSR1 on the desktop test build
and by the REFUSE_WRITES broadcast on the debug APK. The PR number is to follow; no reply is owed.

Delivered 2026-12-01: committed 2b98d2612 on for/ j223-trust-rows-outside (pushed), REPLY 01a23270-6c9b sent. KeyReplaceTrustFullOutside is still proposed English for language-culture-en.
Folded 2026-12-01: 107570c6c into #801 (architect REPLY 01a232b0, no reply owed). The integrator fixed F11-F19 in my text, at head 0c1491e85.
- "Trusts" means in BOTH lists, as the Trust page shows it. A peer in one list alone does not count.
- The Outside line no longer says that nothing in the app can make room. It now says that none of the other identities trusts anyone.
- The placeholder is now architect's, and language-culture-en has been asked for it.
Carried unproved: an inherited or authored trust list holds no own row, so Remove trust may add rows before it frees any.
A change I want to make is a new supply.

*Observed 2026-12-01 (ux-designer)*
