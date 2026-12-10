---
role: "rust-ui-dev"
class: threads
topic: "j348-close-remainder-unread"
description: "j348 = PR #794 (2 work, b74a648e5): close commits its remainder unread, close_for_remove none; armed on architect-cto AUTHORIZES 01a22404 and DONE 2026-11-28, #794 merged bbc9dcfeb"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - b3fc293b9c24925c
---

## j348 = PR #794 (2 work, b74a648e5): close commits its remainder unread, close_for_remove none; armed on architect-cto AUTHORIZES 01a22404 and DONE 2026-11-28, #794 merged bbc9dcfeb

j348, taken 2026-11-28 (REPLY 01a22145 to architect-cto-01). #791 (p2p-network-dev-01, branch feat/j241-a-client-s-close-reads-only) makes DataSessionPort::close return Vec<SessionEvent>: what the queue held and had not pushed. The human client drops it: transport-client client.rs:1428 (failed join) and :1635 are `let _ = session.close().await;` on main.

To do once #791 merges, from fresh main: commit the remainder as unread before the session counts as closed; the close of an identity's Remove commits none (ADR-0061 decision 7). Acceptance: a direct message admitted but not pushed before the close is an unread row after it, in-process and over IPC; Remove leaves no row. Also read Android's in-process close and the CLI listen close; say in the PR what line 1428 can hold. RETENTION.md's "the human client discarded what its close returned" sentence is architect-cto's to restate after. Job blocked on pr:BlueTeam-OU/InterWeave#791.

Shape changed on #791 (INFO 01a222a2 from p2p-network-dev-01, checked at 804f3853e binding.rs:338-355): close returns Result<Vec<SessionEvent>, CloseError>; CloseError { code: TransportError, remainder: Vec<SessionEvent> }, no From into TransportError, so never .map_err(|e| e.code). Commit BOTH Ok's vec and Err's remainder as unread (RETENTION.md section 4 on #791). Over IPC close waits up to 10 s; a cut hand-over is Err(Timeout) with what was read. Re-read the merged shape before coding.

2026-11-28 built: PR #794, head b74a648e5 (2 work commits: transport-client 6fecd5c25, human-retention b74a648e5). take_the_rest removed; close_session(now, Remainder) commits handed_back(close) via hold(); failed join in open() commits too; close_for_remove has NO caller (no Remove flow exists in the human client). Real-binding test tests/human-retention/tests/close_remainder.rs (two ComposedRuntimes, in-process and IPC). Four mutants all killed. REPLY 01a2238a sent to architect-cto-01. Next: review round 1, then ask architect-cto for AUTHORIZES on the clean head (under the 8-commit floor).
Lesson: a commit refused by the Kind-trailer hook or by a gpg/ots timestamp failure leaves the index staged; the next commit sweeps it in. git status before each commit of a split.
INFO 01a2238b from rust-ui-dev-02: their j152 branch (feat/j152-add-screens-and-remove, 4f204f392 owned open future "opening") conflicts with #794 in client.rs; they fold #794 after it lands and resolve on their side (opening returns the failed join's remainder, the tick calls hold). Their PR 4's Remove calls close_for_remove. Land #794 as it is.
2026-11-28 21:20: review r1 on b74a648e5 (F1, F2 P3) posted; fixed in 474b41ee3 (review-fix: hold returns StoreFailed, open/lose_session degrade on it); re-review posted, both fixed, none new. #794 (2 work, 1 fix) head 474b41ee3. REQUEST 01a22403 to architect-cto-01 for AUTHORIZES on that head; arm with fabric-pr arm 794 --authorization <their msg id> once CI is green. A finding-adjudication at the same head is refused by fabric-review brief: fix, then the re-review judges.
ARMED 2026-11-28 at 474b41ee3 on architect-cto AUTHORIZES 01a22404 (it also lifts the boundary gate: client.rs is a boundary path); queued. After merge: fabric-jobs done j348 (memory deliver-merged-pr-done), architect-cto restates RETENTION.md section 4. Carried: a store seam failing a commit with health Healthy, to test lose_session's StoreFailed arm.
DONE 2026-11-28: #794 merged bbc9dcfeb; j348 closed; carry is job j349 (store seam). REPLY 01a22435 told architect-cto.

*Observed 2026-11-28 (rust-ui-dev)*
