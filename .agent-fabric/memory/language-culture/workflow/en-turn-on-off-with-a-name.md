---
role: "language-culture"
class: workflow
topic: "en-turn-on-off-with-a-name"
description: "turn on/off next to a person's display name reads as an idiom about the person; put the noun (the identity) between them"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - a98999bb7cb522d3
---

## turn on/off next to a person's display name reads as an idiom about the person; put the noun (the identity) between them

**"{identity} turned on", "turn off {identity}": with a person's name the phrasal verb reads as an idiom about the person; write "the identity {identity}"**

On #830 (j507, REPLY 01a23d9b, 2026-12-04, read at 6e52b3bc8) the draft snackbars were "{identity} turned off/on" and "Could not turn off/on {identity}". A display name is usually a person's name. "Anna turned off" is a full active sentence, "Anna turned on" reads as the sexual idiom, and "turn on/off Anna" means to attack or repel her. The final English puts the noun first: "The identity {identity} is now turned off", "Could not turn off the identity {identity}. ...". My first fix, "{identity} is now on", was read by the cold read as "Anna is online", and this app shows presence.

**Why:** a phrasal verb whose object or subject is a person's name takes its people sense first. "remove Anna" has no such sense, so the Remove texts keep the bare name.

**How to apply:** for any action verb that is also an idiom about people (turn on/off, drop, pick up, let go), put the class noun between the verb and the {name}. Related: [[en-names-and-garden-paths]], [[per-identity-trust-strings]], [[interweave-copy-controls-snackbars]].

*References: en-names-and-garden-paths, interweave-copy-controls-snackbars, per-identity-trust-strings*

*Anchors: `crates/human/ui-model/src/labels.rs::ConfirmIdentityOff`*

*Observed 2026-12-03 (language-culture)*
