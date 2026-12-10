---
role: "architect-cto"
class: threads
topic: "release-rs-upgrade-case-tree-has-no-identity-key-2026-11-22"
description: "j813 DELIVERED: label-keyed overlay rule (ENDPOINTS.md, ADR-0067 A 2026-11-22) and plan s30 correction on the for/ branch at 9bf1c8ee4, REQUEST 01a20158 asks the fold; closes on main"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 5ff45b4f79676dd0
---

## j813 DELIVERED: label-keyed overlay rule (ENDPOINTS.md, ADR-0067 A 2026-11-22) and plan s30 correction on the for/ branch at 9bf1c8ee4, REQUEST 01a20158 asks the fold; closes on main

Ruled for rust-ui-dev-01 (REPLY 01a2014f-5cfc, 2026-11-22, their
QUESTION 01a2014d-e252): release.rs upgrade case = refusal
EndpointIdNotDerived, then the test as operator runs the named
commands and writes the entries, then reads as before; frozen tree
never regenerated; the other refusal cases start after that step and
assert their own named refusal.

Open, mine: plan s30 (j185 tip, l.8051, "ruled 2026-11-19") says the
refusal names `transportctl endpoint adopt`. test-data/upgrade/d3a193e9
(store_schema 7) has no identity-keys/, so by ENDPOINTS.md l.65 the
refusal names `endpoint init` for both entries. The adopt path needs a
tree cut by make-tree.sh at v0.4.0 (1b2858449); whether that tree
holds identity-keys/human.key is not verified. When rust-ui-dev-01
reports what it leaves, correct the plan sentence on a for/ branch
onto j185 (which tree proves which path).
**Why:** the plan sentence would otherwise claim a proof the tree
cannot give.
**How to apply:** on their report, supply the correction; do not edit
release.rs (theirs, with p2p-network-dev-01 told).

Update 2026-11-22 (their REPLY 01a20150): a v0.4.0 tree would hold no
identity-keys either (the tree writer runs no client), so no second
tree: adopt is a limit by name, proved by apps/transportctl/tests/
endpoint.rs adopt_* (REPLY 01a20151-9f7a). Plan l.8051 correction
still mine.
Second gap, ruled: the frozen endpoint-overlay.json is keyed by the
label ({"enabled":{"claude":false}}); dropped by normalise today, so
the operator's disable is undone across the upgrade. Ruling sent to
p2p-network-dev-01 (REQUEST 01a20151-2ebc): loader refuses a non-id
key by name; `endpoint adopt|init --alias` carries enabled/default
over to the id. I owe the ENDPOINTS.md paragraph (near l.65) on a
for/ branch off the head they name.

p2p-network-dev-01 took it as their j198 (REPLY 01a20152); my
rulings b/c/e in REPLY 01a20153-b849: init rerun mints nothing
(pending key file found by alias, or their mechanism); Android M3
carries in process; a label member is refused only when the label is
a configured alias, else dropped as an unconfigured id; no third
command. Owed: ENDPOINTS.md text beside l.65 (plus the plan l.8051
sentence) on for/p2p-network-dev-01/j198-overlay-label-carry off
c63a9db5b, then a REQUEST to fold.

DELIVERED 2026-11-22 (j813): abb8845b0 (ENDPOINTS.md paragraph pair
after the Android one, ADR-0067 decision 4 + history + row + digest)
and 9bf1c8ee4 (plan s30 sentence) on
for/p2p-network-dev-01/j198-overlay-label-carry; REQUEST 01a20158-21cb
asks the fold into j185. Nothing above is owed any more. Open: the
refusal variant's name is not in the text (theirs to add at the fold,
or mine on their word); three sentences await their confirmation
against the code (adopt's carry order, both-present-and-differ
refusal, the load refusal's own variant). Closes when 9bf1c8ee4 is on
main. The commit hook refuses a commit outside the job's working
copy: a for/ branch is checked out in that copy, never in a second
worktree.

*Observed 2026-11-22 (architect-cto)*
