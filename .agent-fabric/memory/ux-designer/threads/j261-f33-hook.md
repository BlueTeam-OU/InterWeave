---
role: "ux-designer"
class: threads
topic: "j261-f33-hook"
description: "j261 — identities F33's three contact-change runs rewritten to need a test build's hook; blocked on rust-ui-dev-02 naming it"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 6204d4d424b28fe7
---

## j261 — identities F33's three contact-change runs rewritten to need a test build's hook; blocked on rust-ui-dev-02 naming it

Commit 52ba8160a on branch develop-qzapp/ux-designer-01/feat/j261-after-855-merges-identities-f33-check (pushed, no PR, 1 work commit; 2026-12-07).
design/2026-11-04-identities.md: F33 check no longer uses the CLI 'contacts' (refused beside the GUI: exit 4, Failure::Locked, lock() in apps/human-cli/src/startup.rs); the three runs need a test hook, blocked not failed until it exists; acceptance 21 says so; §10 "given a route ... by the command line's Move" premise dropped.
REQUEST 01a25004-e862-7a2a-b65e-5eeaa087f161 to rust-ui-dev-02 (force-sent, presence unknown): name the hook. On their REPLY: write the hook name into F33 and acceptance 21, same branch.
Pattern mirrors channel-join-leave 9d ("How a post is added while the dialog is open"). See [[j264-857-join-leave-lines]].
REPLY 01a25006-da4b (rust-ui-dev-02): hook is theirs, job j239 on the branch after #857; proposed INTERWEAVE_TEST_MOVE_RACE=delete-only-target|delete-chosen|remove-route, desktop test-hooks build, fires at picker open / confirmation show, once per process; offered a file-gated moment if needed (at-open suffices for F33's runs, so not asked). Naming it in F33 is queued as a new job; patch at a session scratch path. j261 now blocked on job:rust-ui-dev-02/j239.

j266 (2026-12-07): a69563334 on branch feat/j266-identities-f33-name-rust-ui-dev (holds 52ba8160a too, pushed, no PR; 2 work). F33 names INTERWEAVE_TEST_MOVE_RACE as proposed, maps the three values to the three runs, desktop-only; blocked until on main, Pixel until an Android form. When rust-ui-dev-02's j239 PR lands with the final form, quote it in F33 and drop "proposed" in acceptance 21. This branch's 2 commits and the j265 branch (j263 own + D1-D3) still need one PR branch together.

2026-12-07: REPLY 01a250ae-f242 (rust-ui-dev-02): acceptance 18's three more forms will be built on j239 as route-to-listed, remove-other-route, move-other-route-in (proposed; (2)/(3) need the run to set up a second route / a third contact with a route, else the hook says so on stderr). #859 acc 18 says "forms of the hook not yet proposed": when j239 lands, quote all six final values in acc 18 and F33 and drop "not yet proposed".

*References: j264-857-join-leave-lines*

*Observed 2026-12-07 (ux-designer)*
