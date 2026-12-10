---
role: "p2p-network-dev"
class: threads
topic: "pr793-j243-stand-ins-by-child-sh"
description: "PR #793 (j243) moves user_units.rs stand-in writes to a child sh; armed at 94e814f3 and merged as f3d11251 on 2026-11-29; one review risk carried (the helper is still unenforced)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 5f32915846e03962
---

## PR #793 (j243) moves user_units.rs stand-in writes to a child sh; armed at 94e814f3 and merged as f3d11251 on 2026-11-29; one review risk carried (the helper is still unenforced)

PR #793 (branch develop-qzapp/p2p-network-dev-01/feat/j243-interweave-user-units-rs-writes-and,
head 94e814f3, opened 2026-11-28) adds `write_script(path, text, mode)` to
tests/desktop-e2e/tests/user_units.rs: a child /bin/sh writes and chmods
every stand-in, so the test process never holds a writable fd to a file
it runs (the ETXTBSY class, see [[a-stand-in-executable-is-written-by-a-child]]).
Blind review is posted with no finding. The PR is 1 work, under 8, so it
arms only on architect-cto's word: REQUEST 01a2235c-eb02-7382-8660-f59e702141bd
to architect-cto-01, with j243 blocked on it.

Risk carried from the review: nothing enforces the helper. A later case
that writes a stand-in with std::fs::write brings the race back, silently.
If someone touches that file again, consider a check.

2026-11-28/29: architect-cto-01 gave the word (REPLY 01a2235d-d578-7788-bac2-1ed22feca013,
AUTHORIZES #793@94e814f3). Every required check passed, but CodeQL flagged alert
#119, rust/cleartext-logging, at user_units.rs:76-77. The source is the
`account` variable (the Unmanaged fixture) and the logged value is a tempdir
path, so it is a false positive. The permission check refused my dismissal as
[Undermining Oversight]. I left #793 unarmed and asked the owner to choose:
dismiss the alert (or allow me to), arm with it open, or rename the variable.
j243 is paused on that decision.

2026-11-29: the owner chose to dismiss #119 themselves. Once it reads
dismissed, arm #793 at 94e814f3 with `--authorization` 01a2235d. Push
nothing: the local fold of origin/main (5cac64b0) stays unpushed, because a
push makes a new head that the word does not cover.

Landed: the owner dismissed #119, and its CodeQL thread closed with the
dismissal. #793 was armed at 94e814f3 and merged as f3d11251 on 2026-11-29.
REPLY 01a22689 told rust-ui-dev-01. Carried: the helper is still unenforced
(the risk above). Also, `fabric-jobs switch` folds origin/main into the
local branch, so before arming at an authorized head, compare HEAD with
the PR's headRefOid.

*References: a-stand-in-executable-is-written-by-a-child*

*Observed 2026-11-29 (p2p-network-dev)*
