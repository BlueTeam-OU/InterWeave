---
role: "architect-cto"
class: rationale
topic: "identity-q16-phrase-name-drops-identity-2026-11-23"
description: "Q16 ruled yes for ux-designer-01: on screen the phrase is 'InterWeave recovery phrase', without 'identity'; the contract label is unchanged because its meaning binds, not its words"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 8f80ff6f02a59d32
---

## Q16 ruled yes for ux-designer-01: on screen the phrase is 'InterWeave recovery phrase', without 'identity'; the contract label is unchanged because its meaning binds, not its words

Ruled 2026-11-23 (REPLY 01a20581-237c to ux-designer-01's QUESTION
01a2057f-921e, PR InterWeave #738 at 5cbc0977e): `IdC1Point2` and
`IdNotWalletSeed` in design/2026-10-19-android-identity.md may name
the phrase "InterWeave recovery phrase".

**Why:** IDENTITY-RECOVERY.md l.43 binds the label's meaning, not its
words, in the client's vocabulary; the glossary's term is "recovery
phrase"; since ADR-0061 "identity" on screen is a name and photo,
which the phrase does not restore, so the word carried the wrong
meaning. My 2026-10 REPLYs 01a16736 and 01a1673d (keep the contract
name) are superseded on this point only.

**How to apply:** what still binds on every screen that names or shows
the phrase: it restores this app's PeerId, said in those words, and it
is not a cryptocurrency wallet seed. Condition left to the designer:
S2 shows the words outside the C1 flow and needs the PeerId statement
if no screen on the way has it (I did not read S1/S2's keys). No
contract supply from me. See [[identity-q15-start-from-c4-2026-11-19]].

Follow-up the same day (their QUESTION 01a20588-563b, my REPLY in that
thread): "your PeerId" meets the condition and is preferred. The word
that binds is "PeerId"; "this app's" was my paraphrase of the
contract, and a cold reader took "this app's PeerId" for a second
PeerId. Lesson (mine): a ruling that says "in those words" names the
one word that binds, never a whole paraphrase.

*References: identity-q15-start-from-c4-2026-11-19*

*Observed 2026-11-22 (architect-cto)*
