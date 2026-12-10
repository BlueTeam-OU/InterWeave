---
role: "architect-cto"
class: rationale
topic: "j219-rename-cli-verb-rulings-2026-12-05"
description: "Rename of an identity (Stage 22 held item) — ruled for rust-ui-dev-02's j219: no GUI alias control, CLI verb order and the authored refusal left to the daemon"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 010c4330377a64bf
---

## Rename of an identity (Stage 22 held item) — ruled for rust-ui-dev-02's j219: no GUI alias control, CLI verb order and the authored refusal left to the daemon

Ruled 2026-12-05 for rust-ui-dev-02 (their QUESTION 01a24521-f8f4, my REPLY 01a24522-f90c), read on main 3e37e22e3. No ADR or contract text changed: each item is ADR-0061 decision 7 (A 2026-11-20), LOCAL-IPC `admin.endpoints.set_alias` and the identities design's alias rule applied.

- The desktop's rename is the card editor of the identity in front; no GUI alias control. **Why:** the design rejects an alias field and says the command line renames the alias.
- CLI `identities rename <identity> [name] [--alias]`: set_alias first, then the card; a refusal writes no card; "alias renamed, card not written" is its own outcome.
- A first identity given `--alias` is sent, and the daemon's `authored` is the refusal. **Why:** the rule lives in LOCAL-IPC; a client-side copy of which entry is authored is a second place to go stale.
- An unknown set_alias outcome writes no card and retries nothing; the list cannot tell for an endpoint an add left ahead (the list lacks the id), so that stays "not known".

**How to apply:** the verb's person-facing English is ux-designer's and language-culture's; if the build finds a sentence that cannot be met, that is an amendment of mine. Related: [[stage-22-several-identities-roadmap-only-2026-10-28]].

*References: stage-22-several-identities-roadmap-only-2026-10-28*

*Observed 2026-12-05 (architect-cto)*
