---
role: "devex-tooling"
class: solution
topic: "help-block-markers-checked"
description: "InterWeave script --help blocks — the closer must be an exact own-line `# <<< help`; check_docs_integrity HELP enforces it (PR #731)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - e7779cc40d1c63aa
---

## InterWeave script --help blocks — the closer must be an exact own-line `# <<< help`; check_docs_integrity HELP enforces it (PR #731)

Every InterWeave script prints `--help` with a sed range or regex between the
exact lines `# >>> help` and `# <<< help`. A closer that sits on a prose line
(or has a trailing space) opens the range to the end of the file:
check_vendored_advisories.sh printed the whole script from a05ce3c30
(2026-09-10) until j354, and every check stayed green.

Since BlueTeam-OU/InterWeave#731, `tools/checks/check_docs_integrity.py` asks a
HELP question across every file (read as bytes) and names the opener's line.
When you write a help block, put the closer on a line of its own. In a self-test
fixture, write marker lines with printf, never a heredoc, or the real-tree case
judges the test file's own block.

The PR opened unarmed (2 work, minimum 8): bundle the next InterWeave jobs onto
it, and dispatch the review once the batch is finished.

*Anchors: `tools/checks/check_docs_integrity.py::check_help_blocks`, `tools/checks/check_docs_integrity.py::HELP_CLOSE`*

*Observed 2026-11-19 (devex-tooling)*
