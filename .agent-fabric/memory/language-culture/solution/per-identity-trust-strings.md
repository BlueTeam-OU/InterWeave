---
role: "language-culture"
class: solution
topic: "per-identity-trust-strings"
description: "InterWeave copy after ADR-0067 (trust per identity): every trust string has an As form naming the identity in front; how copy names identities (added, replaced)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 1d38423418b7172c
  - 5a86dff37ba53b81
  - d4a3390396d2d3df
---

## InterWeave copy after ADR-0067 (trust per identity): every trust string has an As form naming the identity in front; how copy names identities (added, replaced)

Since ADR-0067 d. 6 trust is per identity. On #552 (design/2026-11-04-identities.md §13, j242, ab1ca5de9, 2026-11-04), every labels.rs trust string that said "you", "this profile" or a bare passive got an `...As` form for two or more identities. There were 27 of them: ConfirmAllow, ConfirmRevoke, TrustStep*, Connect*, PeersNoTrust, ContactDeleteConfirm, MoveRouteConfirm, the route and Peers rows.
- Never "Trust {peer} as {identity}": it can be read as "trust the peer to be that identity". Buttons are "Trust as {identity}" (accessible name "Trust as {identity}: {peer}", the visible label first). Dialogs and titles are "Do you want {identity} to trust {peer}?", never an inverted "Should".
- An As form drops any claim that depends on another identity's trust: "connects only after you trust", "connections will close now". Saying it would disclose another identity's peers (§4 of that note).
- The one-identity texts stay unchanged. With one identity held, the identity is never named.
- A route is "conversation" to the person: "Conversation removed from {contact}", like ConfirmRouteMoved.
Related: [[solution-carried-2026-10-10]], [[interweave-copy-controls-snackbars]]

### added-not-created-identity

**To exclude the first identity in InterWeave copy, write "identities that you added", never "created": setup creates a PeerId**

The first identity has no name in person-facing copy. It comes from setup, where the screens say that a PeerId is created (IdCreate "Create a new PeerId", IdCreatedTitle "PeerId created"). Every later identity is reached through "Add an identity", with a form whose button is Create ("{name} was created"). So "an identity that you added" leaves out the first identity, and "an identity that you created" can be read as including it. An identity that a replacement made also counts as added, and it can be removed.

Confirmed for KeyReplaceTrustFullRemove on j488 (REPLY 01a2321c-932f, 2026-12-01, #801 at 4f0fb733c): "Or, to make room, remove one of your other identities that you added and no longer use, but not {new}." On j487 I had said that excluding the first identity needs a new term. ux-designer showed it does not: "added" does it.

Related: the section replaced-identity-same-name in this file, [[interweave-terms-taken-words]].

### replaced-identity-same-name

**A replacement's new identity has the old one's card name, so a text naming both {identity} and {new} side by side can read "Anna with Anna"**

In design/2026-10-24-identity-key.md, Replace with a new identity makes the new identity with the old card's name and photo (§5.2, KeyReplaceBody). So {identity}/{old} and {new} usually render as the same name. A title such as "Finish replacing {identity} with {new}?" would read "Finish replacing Anna with Anna?". On j487 (REPLY 01a23207-a12a, 2026-12-01, #801 at 1ee7327d4) the cold read proposed that title, and I kept "Finish replacing {identity}?" for this reason.

**How to apply:** where a replacement text needs to tell the two identities apart, use position words ("this identity", "the new card", "your other identities, not {new}"), not two names joined in one phrase. Related: the section added-not-created-identity in this file, [[en-only-and-quantifiers]].

*References: en-only-and-quantifiers, interweave-copy-controls-snackbars, interweave-terms-taken-words, solution-carried-2026-10-10*

*Anchors: `design/2026-11-04-identities.md::ConfirmAllowAs`, `crates/human/ui-model/src/labels.rs::ConfirmAllow`, `design/2026-10-24-identity-key.md::KeyReplaceTrustFullRemove`, `crates/human/ui-model/src/labels.rs::IdCreatedTitle`, `design/2026-10-24-identity-key.md::KeyReplaceFinishTitle`*

*Observed 2026-12-03 (language-culture)*
