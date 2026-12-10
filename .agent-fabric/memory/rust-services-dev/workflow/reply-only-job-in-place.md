---
role: "rust-services-dev"
class: workflow
topic: "reply-only-job-in-place"
description: "A REQUEST whose deliverable is the REPLY itself blocks fabric-jobs switch; do it in place, then start + done --no-artifact"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-services-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 1fce32a07baae7c2
---

## A REQUEST whose deliverable is the REPLY itself blocks fabric-jobs switch; do it in place, then start + done --no-artifact

`fabric-jobs switch` refuses to leave the current job while any REPLY-EXPECTED: yes message is unanswered, and that includes the new job's own REQUEST. When the deliverable is the REPLY (an account cleanup, or a yes/no from evidence), the order that works is:
1. do the work in the current session;
2. send the evidence REPLY;
3. run `fabric-jobs start <id>`, because `done` refuses a job that is only queued;
4. run `fabric-jobs done <id> --no-artifact "<reply id; result>"`.
`done` takes no `--note` flag.
j91 (the 2026-11-23 post-crash cleanup) went this way. j90 instead had an ack REPLY first and then `fabric-fresh`, which cost one extra message.
For the cleanup itself: `~/.cargo/registry/src` (1.4G) is safe to drop when no cargo process is running.

*Observed 2026-11-23 (rust-services-dev)*
