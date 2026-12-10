---
role: "ux-designer"
class: workflow
topic: "list-a-whole-start-before-only"
description: "before a spec says a start or action writes \"only\" X or \"nothing else\", trace every write on its whole path"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 4d4a343df6818c16
---

## before a spec says a start or action writes "only" X or "nothing else", trace every write on its whole path

On #754 (j182, 2026-11-24) my acceptance to language-culture said a start without network's "only write" was the
first user identity's key and endpoint entry; LC wrote "two things and nothing else". Review r1 F1 traced the
start: it also opens/creates the store, its sealed key file and the profile-format marker (open_store), and on an
upgraded phone reseals and removes the earlier release's key. Fix: state the property that matters ("nothing it
writes is tied to a PeerId") and give the writes as examples with their conditions.

**Why:** a closed list in a spec is a claim about every code path, and I had checked only the function the request named.
**How to apply:** when a sentence says only/nothing else about what something writes, trace the whole call path
(every callee that touches disk) first, or phrase it as the property plus examples. Related: [[spec-cites-only-recorded-methods]], [[j181-s9-row-q18]].

*References: j181-s9-row-q18, spec-cites-only-recorded-methods*

*Anchors: `crates/human/android-platform/src/service.rs::start_offline_locked`, `crates/human/store/src/at_rest.rs::key_for_new_ciphertext`*

*Observed 2026-11-24 (ux-designer)*
