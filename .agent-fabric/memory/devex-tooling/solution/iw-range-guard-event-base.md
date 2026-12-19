---
role: "devex-tooling"
class: solution
topic: "iw-range-guard-event-base"
description: "InterWeave's only commit-range CI guard is validate_adr_index AMENDED; it takes the event's base, not the origin/main merge-base"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 591fcb596ad4577f
  - 713181c3a04791ca
---

## InterWeave's only commit-range CI guard is validate_adr_index AMENDED; it takes the event's base, not the origin/main merge-base

InterWeave CI does not run the fabric's dir-authority and attribution commit guards. The one guard there that walks a range is
`tools/checks/validate_adr_index.sh`'s AMENDED phase. Since PR 790 (j376, head d391dacbe, merged 0d6e8fd5 on 2026-11-28), the `tree checks` step passes
`--base` from `pull_request.base.sha || merge_group.base_sha || event.before`. The script's default, the merge-base with
origin/main, is HEAD itself on a push, so it compared an empty range and reported OK.

Mutation trap: if the `^{commit}` peel is dropped, an absent full sha still exits 2, but later and with the message
"no digest at base". So the self-test checks the "does not resolve" message, not only the exit code.

**Why:** a range guard whose default base is the merge-base with origin/main compares HEAD with itself on a push to main, an empty range, and reports OK without checking anything.
**How to apply:** for any new range guard in a repository's CI, take the base from the event, and fail when that base does
not resolve as a commit in the clone. Related: [[grep-q-pipefail-silent-pass]].

*References: grep-q-pipefail-silent-pass*

*Anchors: `.github/workflows/ci.yml::validate_adr_index.sh --base`, `tools/checks/validate_adr_index.sh::$BASE^{commit}`*

*Observed 2026-11-28 (devex-tooling)*
