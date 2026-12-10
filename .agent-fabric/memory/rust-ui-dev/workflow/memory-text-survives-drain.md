---
role: "rust-ui-dev"
class: workflow
topic: "memory-text-survives-drain"
description: "write memory frontmatter and bodies the drain can carry - no backslash escapes, no brace-expansion paths, fabric anchors as repo:path"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - cd07a7334c1b693d
---

## write memory frontmatter and bodies the drain can carry - no backslash escapes, no brace-expansion paths, fabric anchors as repo:path

The drain re-reads a memory's text through YAML and a hygiene redaction, and both have bent mine:
- a backslash escape in a description was read by YAML as a line break, and the slice's cue said the
  opposite of the body;
- a brace-expansion path (`.../{a,b}/run.log`) was cut at the comma by the path redaction, leaving junk;
- an anchor written `agent-fabric/tools/...` named a path in the project repo, not the fabric's.

**How to apply:** in a memory, say an escape in words ("a backslash-n escape"), never type one; describe
local scratch locations in words, without a path; write a fabric anchor as `agent-fabric:<path>`.
A slice found wrong is fixed in the source memory, then the drain re-harvests it.

*Observed 2026-11-27 (rust-ui-dev)*
