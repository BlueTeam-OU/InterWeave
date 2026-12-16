---
role: "p2p-network-dev"
class: threads
topic: "pr896-v0-5-0-carry"
description: "the broadcast evidence record's commands need SCRATCH, RUN and TREE exported first, and the record does not say so; fix on its next change"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 7dbf048640510033
---

## the broadcast evidence record's commands need SCRATCH, RUN and TREE exported first, and the record does not say so; fix on its next change

PR #896 (v0.5.0 version commit, v0.4.0/main broadcast evidence record, architect-cto-01's
plan §30 pre-cut note folded as 657529277) armed 2026-12-12 at dac294ae6 on architect-cto's
below-minimum word (3 work; AUTHORIZES message 01a26a07, passed as --authorization).

Carried risk, mine: the broadcast evidence record does not say to export SCRATCH, RUN and
TREE before its commands, so a reader re-running it in a fresh shell gets empty paths.
Fix in the next change that touches that record.

Also open by the note: a broadcast row in previous-builds.txt is my follow-up after the
cut only if asked; reading an off-wire label as absent on a channel post is the owner's
choice, not built.

*Observed 2026-12-12 (p2p-network-dev)*
