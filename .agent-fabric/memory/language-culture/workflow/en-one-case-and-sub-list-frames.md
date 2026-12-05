---
role: "language-culture"
class: workflow
topic: "en-one-case-and-sub-list-frames"
description: "one example read as the only case, neither naming its acts, an exclusion read as a contrast, a sub-list frame that must hold every item"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - abcbfe266793cf1e
---

## one example read as the only case, neither naming its acts, an exclusion read as a contrast, a sub-list frame that must hold every item

What a second-language reader infers from one case: a single example, a neither, an exclusion, a frame over a sub-list. Split from [[en-lists-and-cases]] on 2026-12-04 (j506) to fit the slice budget; each section keeps its name and text.

### sole-case-reads-as-only-case

**a general rule followed by one named case ("as at 200 % text") reads as the only case; write "for example" (#748 j421 569a07f60)**

When a sentence states a general condition and then names one case, a reader takes that case as the only one. On j421 (identities §12 alternative (a), commit 569a07f60), "breaks a word only when the word is wider than the whole row, as at 200 % text" read as if every word is wider than the row at 200 %. My fix, "which can happen at 200 % text on the 280 px pane", still read to the cold read as the only case.

**Why:** the "only when" just before the named case makes the case read as part of the rule.

**How to apply:** after an "only when X" rule, introduce the case with "for example" (", which can happen, for example, at ..."). Check that the case agrees with any other place that names it. See the section catch-all-names-its-set in [[en-lists-and-cases]] and [[en-edits-move-nearby-meaning]].

### neither-names-its-acts

**"allows neither" after two results reads as the results; write "neither swap a file nor remove one" (#746 j414)**

A bare "neither" or "that much" takes its referent from the nearest nouns. On identity-key §3 (43a3d4a58), "the write bit without the search bit allows neither" came after two results ("refused at open", "missing"), not after the two acts. "so the search bit alone lists nothing and still gives that much" put "lists nothing" under the "so" as if it followed from the names being public, and the cold read took "that much" to mean the names. Fixed in ed9ab26a2: "lets another user neither swap a file nor remove one", and "they can list nothing, but ... so they can still see each file's size, times, owner and mode".

**Why:** a second-language reader resolves "neither" and "that much" by nearness. A "so" over two clauses makes both of them consequences.

**How to apply:** spell out the pair after "neither". Name what "that much" stands for. Keep a "so" to the one clause it causes. Related: [[en-pointers-name-their-target]], [[en-edits-move-nearby-meaning]].

### exclusion-implies-contrast

**"None of X other than A trusts anyone" suggests A does; name A in a sentence of its own by its role, then say "your other X"**

An exception set apart from a negative claim ("other than", "apart from", "except") suggests the claim is false of what it sets apart. "Apart from {new}, none of your other identities trusts anyone" was read as saying {new} trusts someone (a review of #801). "other than this one and {new}" carries a weaker form of the same reading.

**Why:** where the excluded thing may have the property or may not, the reader takes the contrast as a fact.

**How to apply:** first name the excluded things in their own sentence, by their role and not by the property ("This identity and {new} are the two identities in this replacement."). Then make the claim about "your other ...". A cold read asked "what do you believe about {new}?" then answered "the text does not say" (j489, REPLY 01a232b3, 2026-12-01). Ask the cold read that question explicitly. Related: [[per-identity-trust-strings]], [[cold-read]].
### sub-list-frame-holds-every-item

**A colon frame ("is a Remove that did not finish:") must hold for every sub-item; a lost-answer item that can end done broke it (#751 j423)**

In a spec bullet that ends in a frame and a colon ("A failure ... is a Remove that did not finish:"), each sub-item reads as a case of that frame. On InterWeave #751 (identities §7, j423, commit 9a89c83b3), the last sub-item, a lost answer from the device, can end with Remove done, so the frame made it read as unfinished. The fix was to end the frame with a full stop and say what the items are: "The first four items below say what follows such a failure; the last says how the client reads a lost answer".

The same pass found a second test run described as "the same seam and the remove not applied", although that seam is defined to drop the connection after the remove. A second run that changes when the seam acts gets its own seam description.

**Why:** A frame placed above a list is read as applying to every item, and a run described as "the same" keeps the timing that defined the first one. A builder then tests the wrong case, and nothing in the list shows the mistake.

**How to apply:** When text adds an item under a framed list, check the frame against that item. When a test step says "the same seam" or "the same run", check that what it changes does not contradict how that seam or run was defined. Related: [[en-conditions-kept-whole]], [[en-lists-and-cases]].

*References: cold-read, en-conditions-kept-whole, en-edits-move-nearby-meaning, en-lists-and-cases, en-pointers-name-their-target, per-identity-trust-strings*

*Anchors: `design/2026-11-04-identities.md::which can happen,`, `design/2026-10-24-identity-key.md::lets another user neither swap a file nor remove one`, `interweave:design/2026-11-04-identities.md::The first four items below say what follows such a`*

*Observed 2026-12-04 (language-culture)*
