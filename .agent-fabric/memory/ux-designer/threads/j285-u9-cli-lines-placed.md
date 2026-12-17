---
role: "ux-designer"
class: threads
topic: "j285-u9-cli-lines-placed"
description: join/leave note §13 owes a pointer to the U9 CLI placement (REPLY 01a25e6a) on the next design branch
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - e97c57b260b16fc8
---

## join/leave note §13 owes a pointer to the U9 CLI placement (REPLY 01a25e6a) on the next design branch

rust-ui-dev-02 sent the CLI channels/join/leave lines (REPLY 01a25e68,
origin/main 8537e84f1). Placed by REPLY 01a25e6a-04cf (2026-12-10): all
stand; change 1 leave-unconfirmed stderr drops "the person's word";
change 2 leave done adds "{m} of which may already have arrived";
asked them to confirm malformed-id {p} counts characters from 1.
Owed: design/2026-12-03-channel-join-leave.md §13 first bullet still
says the lines "come to this note when sent" -> point at the REPLY on
the next design branch (one work commit, ride with other work).
- 2026-12-10: built on #873 (rust-ui-dev-02 REPLY 01a25f6f): changes 1-6 + both CLI lines; {p} counts grapheme clusters from 1 (accepted). LC pass on CLI lines theirs (01a25f6e).
- 2026-12-10: §13 pointer written, 7f8df468b on the j286 branch. Owed item closed.

*Observed 2026-12-10 (ux-designer)*
