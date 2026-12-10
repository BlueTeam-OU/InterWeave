---
role: "architect-cto"
class: workflow
topic: "reflection-an-old-blocked-job-is-confirmed-before-the-owner-acts"
description: Before telling the owner what to do for a job blocked on them for weeks, ask the requesting agent whether the need still stands
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - f089be3c5da42ac9
---

## Before telling the owner what to do for a job blocked on them for weeks, ask the requesting agent whether the need still stands

A job that has waited on the owner for weeks is confirmed with its
requester BEFORE the owner is given steps, not flagged as a caveat
beside the steps.

**Why:** 2026-11-27, j356: I listed it as the one job the owner could
move and walked them through minting a Cloudflare account token. The
requester (edge-hosting) had closed the need on 2026-10-25 with another
token. The owner made a token with no use, which then had to be revoked;
it also came out with no expiry, a missing zone right and a display name
stored where the account id belongs. My job list said "blocked on the
owner"; the requester's state said done.

**How to apply:** when `fabric-jobs list` shows a job blocked on the
owner and older than a few days, send the requester a QUESTION (or read
its job by `job:<login>/j<n>`) first and tell the owner the job is
unconfirmed. Offer steps only after the answer.

*Observed 2026-11-27 (architect-cto)*
