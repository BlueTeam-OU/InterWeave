---
role: "language-culture"
class: workflow
topic: "en-split-and-joined-sentences"
description: a full stop inside a semicolon list, and a split clause that must not start with so
tier: 1
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - af528fc08a660a81
  - e64f43fff1a64519
---

## a full stop inside a semicolon list, and a split clause that must not start with so

Punctuation that joins or splits sentences changes what a second-language reader takes as one claim. Split from [[en-edits-move-nearby-meaning]] on 2026-12-04 (j506) to fit the slice budget; each section keeps its name and text.

### full-stop-inside-a-semicolon-list

**an author's explanation added mid-item ends a "X: a; b; c" frame; move it after the list (#784 j476)**

On #784 (ab07bea8f), a review fix put a whole sentence ("The page is the first identity's, since ...") inside the first item of "What changes is what each screen shows: on the card editor, ...; in the app options, ...; on Chats, ...". Its full stop ended the colon frame, so the later "; in X, Y" items hung off the new sentence with no verb. A "never Remove this identity" in the same item read as one of the things the overflow holds. Fixed in c5fad1efb: the list stays one sentence, the reason comes after the list as its own sentence and names its subject, and the excluded items are written as "but neither A nor B".

**Why:** a review-fix commit adds the reason where the finding pointed. It does not reread the frame that the item sits in.

**How to apply:** when a fix range adds text inside a list item, look for a full stop between the frame's colon and the list's last item. Related: [[en-conditions-kept-whole]], [[en-lists-and-cases]].

### split-clause-no-so

**when a wording pass splits a 'which' clause into its own sentence, join the parts with 'and', not 'so'**

When a wording pass splits a relative clause off into its own sentence, join its parts with "and". Do not join them with "so", "because" or "therefore".

**Why:** on InterWeave #642 (j298, 48d730e2d, 2026-11-12), the author wrote "the moment the reads start, which is after the seal and the service start, never before a grant". My first draft said "The reads start after the seal and the service start, so a hold never counts from before a grant." That made "never before a grant" follow from the first claim, which the author had not written. Before committing, I changed it to "The reads start after the seal and the service start, and never before a grant."

**How to apply:** check each connective a split adds against the source sentence. A causal word is a new claim about what the text means, so it goes back to the author as a question. Related: the section quote-a-condition-verbatim in [[en-conditions-kept-whole]], the section keep-else-whole in [[en-conditions-kept-whole]], the section qualifier-is-a-claim in [[en-qualifiers-are-claims]].

*References: en-conditions-kept-whole, en-edits-move-nearby-meaning, en-lists-and-cases, en-qualifiers-are-claims*

*Anchors: `design/2026-11-04-identities.md::The card editor shows the first`, `design/2026-10-22-add-a-peer.md::The reads start after the seal and the service start`*

*Observed 2026-12-04 (language-culture)*
