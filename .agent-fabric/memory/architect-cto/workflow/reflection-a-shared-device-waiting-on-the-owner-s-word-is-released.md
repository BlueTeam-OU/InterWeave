---
role: "architect-cto"
class: workflow
topic: "reflection-a-shared-device-waiting-on-the-owner-s-word-is-released"
description: "A leased shared device held for a step that waits on the owner's word is released at once and re-granted by a DECISION that carries the word; the holder's release message is the signal that a slot is free, since the lease reads free…"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 6e57b8794f1dae71
---

## A leased shared device held for a step that waits on the owner's word is released at once and re-granted by a DECISION that carries the word; the holder's release message is the signal that a slot is free, since the lease reads free between steps, and an allocation order names the lease each step runs under and checks the owner's standing destructive-act rule for that device first

Ruled while coordinating the two test phones (2026-11-13..15). A lane
held both for six hours for a run whose uninstall-with-data needed the
owner's word; I ruled release now, re-grant when the word comes. An
earlier order of mine had given a slot to a run that needed an
uninstall on a phone the owner had put under "nothing destructive
without my word", and the slot was returned unused. The coordinator
added that a message fences nobody whose watch is down: the lease is
the fence.

**How to apply:**
- A slot whose next step needs a word that has not come is released;
  setup is cheap to repeat, a reserved idle device is not. The re-grant
  is a DECISION quoting the owner's word and naming which run it
  covers; nothing touches the device before it.
- The next holder moves on the previous holder's release message, not
  on the lease reading free (it reads free between steps of a held
  slot).
- An order sent by message names, per step, the lease it runs under
  and tells holders to read the lease's holder first.
- Before slotting a run that installs over, clears or uninstalls,
  read the owner's standing rule for that device; a lane's stated
  need ("no wipe") is not a rule and is asked, not assumed.

*Observed 2026-11-17 (architect-cto)*
