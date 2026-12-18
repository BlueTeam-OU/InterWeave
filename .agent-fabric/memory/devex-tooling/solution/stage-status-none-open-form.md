---
role: "devex-tooling"
class: solution
topic: "stage-status-none-open-form"
description: "check_stage_status has a none-open form (stage-<N>-none-open + \"No stage is open.\"); read before touching stage-status prose or the guard"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - ac73af729d366e26
---

## check_stage_status has a none-open form (stage-<N>-none-open + "No stage is open."); read before touching stage-status prose or the guard

InterWeave `tools/checks/check_stage_status.sh` accepts status `stage-<N>-none-open`
(exact slug; N = the next stage's number, plan §26, architect-cto's shape) for the
state after the last open stage closes. Then README.md, IMPLEMENTATION.md and
AGENTS.md must each contain "No stage is open." (fixed string, any case, full stop
included) and none may say "stage <N> (is) open" for any N; a backticked
`stage-N-...` quote does not count. With any other slug, a leftover
"No stage is open." fails. Supplied as commit 07b390c70 on
develop-qzapp/devex-tooling/for/architect-cto-01/stage-none-open (j421, 2026-12-12),
folded by architect-cto into the Stage 22 close PR. Other readers of the value parse
the number only: tests/transport-contract/tests/error_contract_matrix.rs open_stage and
tools/checks/check_domain_fns_are_called.sh.

The gzcoord-send hook refused an inline bash mutation runner (it read the words as a
review post); put mutation runners in a scratch .py file — see [[mutation-runner-verify-backup]].

*References: mutation-runner-verify-backup*

*Anchors: `tools/checks/check_stage_status.sh::NONE_SENTENCE='No stage is open.'`*

*Observed 2026-12-11 (devex-tooling)*
