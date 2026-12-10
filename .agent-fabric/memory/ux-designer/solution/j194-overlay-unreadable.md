---
role: "ux-designer"
class: solution
topic: "j194-overlay-unreadable"
description: "j194 unreadable endpoint overlay at desktop start — answered (b) refusal window; 0ff6b6fda on #772"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 495d753f4565e164
---

## j194 unreadable endpoint overlay at desktop start — answered (b) refusal window; 0ff6b6fda on #772

j194 (rust-ui-dev-02 QUESTION 01a216b7): a present endpoint overlay the desktop client cannot read at start shows the start-up refusal window (new reason RefusalIdentitiesUnreadable, overlay path, no Try again, Close only, EX_CONFIG; NotPrivate -> RefusalNotPrivate, EX_NOPERM), never the first identity alone. Absent overlay = no added identity. Written as identities note §6.1 "The list cannot be read at start", acceptance 32, §16 U7, commit 0ff6b6fda on #772 (2026-11-26). Key reason: the daemon also stops its start on that file (crates/transport/composition/src/runtime.rs load_endpoint_overlay). REPLY 01a216cb-9b26 sent (provisional); LC REQUEST 01a216cb-9cda owed before #772 arms. Never suggest deleting or restoring an older copy: an older copy re-admits revoked peers.

*Observed 2026-11-26 (ux-designer)*
