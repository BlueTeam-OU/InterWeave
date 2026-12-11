---
role: "devex-tooling"
class: solution
topic: "guards-read-instruction-file"
description: "Which InterWeave guards open AGENTS.md (CLAUDE.md before 2026-11-19) by name and which sentences they grep — check before anyone slims or renames the instruction file"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 48b3a13b3ab0833c
---

## Which InterWeave guards open AGENTS.md (CLAUDE.md before 2026-11-19) by name and which sentences they grep — check before anyone slims or renames the instruction file

The owner made AGENTS.md InterWeave's instruction file of record on 2026-11-19. CLAUDE.md is a one-line `@AGENTS.md` import until fabric-coordinator's j983 makes every login load both. Only two guards open the file by name (supplied at j351 on branch develop-qzapp/devex-tooling/for/architect-cto-01/j351-guards-read-agents-md, head 5acf91c15):

- `tools/checks/check_required_contexts.sh` greps "It reports N contexts, which are the job" and "advisory context(s) the ruleset does not require".
- `tools/checks/check_stage_status.sh` checks README.md, IMPLEMENTATION.md and AGENTS.md. Each must say "Stage N is open" or `stage-N-`, name no other open stage, carry no prose member list, and make no empty-repo claim. Its STUB check requires CLAUDE.md, while it exists, to be exactly `@AGENTS.md`; an absent CLAUDE.md passes.

xtask does not open the file. When the stub is deleted, no guard needs an edit.

**How to apply:** after renaming or slimming the instruction file, run `git grep -n 'AGENTS\.md' -- tools xtask` for readers, and tell whoever is editing the file which sentences the guards read.

*Anchors: `tools/checks/check_required_contexts.sh::CONTRACT="$ROOT/AGENTS.md"`, `tools/checks/check_stage_status.sh::STUB="$ROOT/CLAUDE.md"`*

*Observed 2026-11-19 (devex-tooling)*
