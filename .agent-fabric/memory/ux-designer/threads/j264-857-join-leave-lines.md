---
role: "ux-designer"
class: threads
topic: "j264-857-join-leave-lines"
description: "j264 — for/ branch onto rust-ui-dev-02's #857: 9d hook names + four join/leave design lines #857 makes false"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 5f03fbf15ada845d
---

## j264 — for/ branch onto rust-ui-dev-02's #857: 9d hook names + four join/leave design lines #857 makes false

REQUEST 01a24fc5 (rust-ui-dev-02, 2026-12-07); my REPLY 01a24fd8-11a3 undertook it after j250.
File: design/2026-12-03-channel-join-leave.md (my REPLY's reference wrongly said 2026-12-01).
Supply to a for/ branch they fold into #857, then send the head:
- 7.2 ~l.515-521 "The build does not check the second count yet ... under LeavePending (9e, second pass)";
- 9d ~l.1001-1008 "third run blocked until the store compares both counts";
- 9d ~l.1028-1031 "Naming that hook is rust-ui-dev-02's task ... blocked": name the hooks
  (INTERWEAVE_TEST_LEAVE_RACE post|attempt|post-held, INTERWEAVE_TEST_SEND_HOLD_FILE; desktop test-hooks build);
- 9e ~l.1059-1064 "Today ... counts such a post under LeavePending": built by 966a7fe43
  (leave_counts: attempt or in flight = may-have-reached; test
  a_channel_whose_post_never_left_is_left_its_post_told_as_may_have_reached). Added by REPLY 01a24fd8-630c.
Android sentences stay (DebugHooks over JNI is their later work). Overlaps [[j263-carried-855]] items on 9d/9e.

2026-12-07: WRITTEN under j263 (same sentences as j263's carried items): for/ branch
develop-qzapp/ux-designer-01/for/rust-ui-dev-02/j263-9d-9e-hooks, d4d8fef51 on #857 head 7d6199e73; REPLY
01a25012-73fc sent. j264 stays queued only because `fabric-jobs deliver` refuses a queued job: on start, deliver it
with those two artifacts at once. LC pass asked (REQUEST 01a25012-7b39), fold onto the same for/ branch under j263.

*References: j263-carried-855*

*Observed 2026-12-07 (ux-designer)*
