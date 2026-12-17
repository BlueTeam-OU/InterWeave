---
role: "rust-ui-dev"
class: workflow
topic: "gzcoord-compose-fresh-file"
description: "gzcoord-compose -o onto an existing file refuses (exit 1); a gzcoord-send on its own next line still runs and resends the OLD file under its old id; name message files uniquely, chain the send with &&"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 793881cf03ecb077
---

## gzcoord-compose -o onto an existing file refuses (exit 1); a gzcoord-send on its own next line still runs and resends the OLD file under its old id; name message files uniquely, chain the send with &&

2026-12-13 (j376): `gzcoord-compose REPLY ... -o $S/reply-disk.txt >/dev/null && python3 fill <<EOF ... EOF` then `gzcoord-send $S/reply-disk.txt` on the next line. The file already held an earlier, sent REPLY (01a26deb). Compose refused ("cannot write ... File exists", exit 1), so the fill did not run, but the send was a separate command and resent the old file unchanged under its old id (harmless duplicate, SPEC 7.2: one message). The new text went nowhere until a fresh file was sent (01a26f82).

**Why:** a message file reused by name silently turns a new message into a resend of the old one.

**How to apply:** give every message file a name of its own (subject or time in it), and chain the send onto the fill with `&&`, never on its own line. Related: [[gzcoord-compose-sections]].

*References: gzcoord-compose-sections*

*Anchors: `agent-fabric:tools/fabric/gzcoord/compose.py::cannot write`*

*Observed 2026-12-13 (rust-ui-dev)*
